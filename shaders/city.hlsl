// Draws the scene of Ciudad de datos: a flight over a city of glass blocks in fog, with data in the
// walls and lights along the streets. Compile it with build.sh. Its depth of field, glow and grain
// are the ones in drift.hlsl, so the first four rows of the buffer are the same in both.
// uv goes from the top left corner and y of the world goes up. R: width, height, time and grain.
// C.x: first row of blocks, and C.y: how far we are into it, apart so that they stay exact.
// O.x: fade, O.y: night. S.xy: size of the target.
// change.hlsl also uses what is not inside of #ifndef CHANGE.
#ifndef CHANGE
cbuffer Moment : register(b0) { float4 R, C, O, S; };
#define ROW C.x
#endif
/* 0 is the finest. Each entry point sets it. */
static int detail=0;

#ifndef CHANGE
float sq(float x){return x*x;}
float hash(float2 p){float3 q=frac(float3(p.x,p.y,p.x)*0.1031);q+=dot(q,q.yzx+33.33);return frac((q.x+q.y)*q.z);}
float noise(float2 p){
  float2 i=floor(p),f=frac(p);f=f*f*(3.0-2.0*f);
  return lerp(lerp(hash(i),hash(i+float2(1,0)),f.x),lerp(hash(i+float2(0,1)),hash(i+float2(1,1)),f.x),f.y);
}
#endif
float3 air(float3 d){
  float n=noise(float2(d.x*2.6,d.y*5.0)+R.z*0.012);
  float up=d.y+0.03;
  float3 c=lerp(float3(0.0004,0.0050,0.0110),float3(0.013,0.090,0.168),exp(-abs(up)*5.6));
  /* A band of light behind the city, brighter to one side, and a breath of violet. */
  c+=float3(0.030,0.150,0.200)*exp(-sq(up*9.0))*(0.35+0.65*exp(-sq(d.x+0.18)*5.0));
  c+=float3(0.018,0.014,0.058)*exp(-sq(d.x-0.45)*5.0-sq(d.y-0.12)*14.0);
  return c*(0.72+0.56*n)*lerp(1.12,0.34,O.y);
}

/* Lights that run along the streets, which lie on the whole numbers. */
float run(float across,float along,float first,float axis,float wide){
  float k=floor(across+0.5),n=hash(float2(k+first,axis*17.0+4.0));
  if(n<0.34)return 0.0;
  float dir=n>0.67?1.0:-1.0,f=frac(along*0.050*dir-R.z*(0.030+0.040*n)+n*31.0);
  /* A long wake, and another shorter light behind it. */
  float g=frac(f+0.37),comet=pow(abs(f),16.0)*smoothstep(1.0,0.994,f)+0.45*pow(abs(g),40.0)*smoothstep(1.0,0.994,g)+0.030;
  float x=across-k;
  return comet*(exp(-x*x/wide)+0.20*exp(-x*x/(wide*30.0)));
}
float traffic(float2 p,float wide){return run(p.x,p.y+ROW,0.0,0.0,wide)+run(p.y,p.x,ROW,1.0,wide);}

/* The fog moves slowly between the blocks, thicker in some districts. */
float fogAt(float3 w,float s){
  w.z+=ROW;
  float n=noise(w.xz*0.42+float2(R.z*0.045,-R.z*0.028));
  if(detail==0)n=0.68*n+0.32*noise(w.xz*1.25-float2(R.z*0.05,R.z*0.02));
  float low=exp(-max(w.y,0.0)*(4.2-2.4*n))*(0.16+0.80*n);
  return 1.0-exp(-s*s*0.0024)*(1.0-clamp(low,0.0,0.90));
}

/* Pale far away, dark between the blocks nearby. */
float3 fogColor(float3 d,float s){return air(float3(d.x,-0.03,d.z))*lerp(0.26,0.80,1.0-exp(-s*s*0.0030));}

#ifndef CHANGE
/* From 1 to 2 when the scene is small, so that the thin lines do not break into dots. */
float coarse(){return clamp(720.0/S.y,1.0,2.0);}
#define RAISED(y) y
#define FIRST first>39.0
#endif

/* One box of glass. It adds its colour to sum and takes its share of left. */
void block(float3 o,float3 d,float3 m,float2 cell,float3 mid,float3 h,float top,float id,float end,inout float3 sum,inout float left,inout float first){
  float3 e=o-mid,a=-m*e-abs(m)*h,b=-m*e+abs(m)*h;
  float s=max(max(a.x,a.y),a.z),f=min(min(b.x,b.y),b.z);
  if(s>=f||s<0.05||s>end)return;
  float3 p=e+d*s,w=o+d*s,g=h-abs(p);
  bool roof=a.y>=max(a.x,a.z),sideX=a.x>a.z;
  float edge=roof?min(g.x,g.z):min(g.y,sideX?g.z:g.x);
  float lw=0.007+s*0.0019*coarse(),rim=smoothstep(lw*1.8,0.0,edge)*exp(-s*0.075);
  float deep=f-s,up=clamp(w.y/top,0.0,1.0),night=O.y;
  /* Some blocks lean to blue or violet. */
  float3 tint=lerp(float3(1.0,1.0,1.0),float3(1.5,0.72,1.10),smoothstep(0.62,0.95,hash(cell+5.2)));
  float3 c=roof?float3(0.012,0.092,0.140)*(0.75+0.5*smoothstep(0.0,0.5,edge/max(min(h.x,h.z),0.01))):float3(0.0010,0.0120,0.0230)*(0.4+1.5*up);
  /* The faces turned to the glow of the horizon catch it. */
  if(!roof)c+=float3(0.004,0.032,0.052)*(sideX?0.45:1.0)*(0.3+0.9*up);
  c+=float3(0.004,0.044,0.070)*deep*(0.35+0.65*up);
  c*=tint*lerp(1.0,0.50,night);
  c+=float3(0.11,0.46,0.58)*rim*(roof?0.60:0.20);
  /* Data: rows of light inside the walls, whose length changes from time to time. */
  if(!roof&&s<17.0&&id>0.30){
    float u=sideX?p.z/h.z:p.x/h.x,row=RAISED(w.y)*9.0,k=floor(row);
    float beat=R.z*0.10+hash(float2(k,id*91.0))*9.0,q0=floor(beat),q1=frac(beat);
    float2 at=float2(k+id*57.0,sideX?3.0:8.0);
    float len=lerp(hash(at+q0*1.7),hash(at+q0*1.7+1.7),smoothstep(0.75,1.0,q1));
    float on=step(0.52,hash(at+40.0));
    float bar=smoothstep(0.30,0.18,abs(frac(row)-0.5))*smoothstep(len*1.6-0.72,len*1.6-0.80,u)*smoothstep(-0.84,-0.78,u);
    c+=float3(0.035,0.270,0.360)*bar*on*smoothstep(17.0,6.0,s)*smoothstep(0.10,0.30,up)*lerp(0.62,0.80,night);
  }
  /* A few breathe from inside, and now and then a pulse climbs a tower. */
  float life=smoothstep(0.80,1.0,hash(cell+77.7))*sq(0.5+0.5*sin(R.z*0.30+id*50.0));
  c+=float3(0.035,0.330,0.460)*life*(0.20+deep)*(0.25+0.75*up);
  float climb=frac(R.z*0.055+id*13.0)*3.2;
  if(RAISED(top)>1.0)c+=float3(0.10,0.62,0.78)*exp(-sq((RAISED(w.y)-climb*RAISED(top))*5.5))*(roof?0.0:0.55)*step(0.45,hash(cell+12.0));
  float fres=pow(abs(1.0-abs(roof?d.y:(sideX?d.x:d.z))),4.0);
  c+=air(float3(d.x,abs(d.y)*0.25,d.z))*fres*(roof?1.0:0.6);
  /* The lights of the street on the foot of the walls. */
  if(!roof&&w.y<1.0)c+=float3(0.12,0.80,1.00)*traffic(w.xz,0.055)*exp(-w.y*3.4)*lerp(0.55,0.85,night);
  float alpha=clamp(0.52+0.30*fres+0.15*rim+0.14*deep,0.0,0.94);
  c=lerp(c,fogColor(d,s),fogAt(w,s));
#ifdef CHANGE
  c=lerp(Haze,c,exp(-s*s*Q.y));alpha*=solid;
#endif
  sum+=left*alpha*c;left*=1.0-alpha;
  if(FIRST)first=s;
}

#ifndef CHANGE
float4 sceneAt(float2 uv){
  float t=R.z;
  float2 q=(uv-0.5)*float2(R.x/R.y,1.0)*1.08*clamp(1.2*R.y/R.x,1.0,1.7);
  float yaw=0.17*sin(t*0.031),roll=0.045*sin(t*0.031+1.2),pitch=-0.30+0.045*sin(t*0.047);
  q=float2(q.x*cos(roll)-q.y*sin(roll),q.x*sin(roll)+q.y*cos(roll));
  float3 d=normalize(float3(q.x,-q.y,1.0));
  d.yz=float2(d.y*cos(pitch)+d.z*sin(pitch),d.z*cos(pitch)-d.y*sin(pitch));
  d.xz=float2(d.x*cos(yaw)+d.z*sin(yaw),d.z*cos(yaw)-d.x*sin(yaw));
  d+=1e-5;
  float3 o=float3(0.5+1.0*sin(t*0.037),2.75+0.30*sin(t*0.041),C.y);
  float3 sum=float3(0.0,0.0,0.0),back=air(d);float left=1.0,first=40.0;
  float reach=detail==0?36.0:(detail==1?26.0:20.0),tg=d.y<0.0?-o.y/d.y:1e5,end=min(tg,reach);
  int most=detail==0?54:(detail==1?36:27);
  float2 cell=floor(o.xz),st=sign(d.xz),inv=1.0/abs(d.xz);
  float2 next=(st*(cell-o.xz)+0.5+0.5*st)*inv;
  float3 m=1.0/d;float in_=0.0;
  for(int i=0;i<most;i++){
    float go=min(next.x,next.y);
    float2 at=cell+float2(0.0,C.x);
    float n=hash(at+0.5),n2=hash(at+19.3),side=abs(cell.x-0.5);
    if(n>0.17){
      /* Low in the middle, where we fly; districts of towers at the sides. */
      float zone=noise(at*0.16+9.0),tall=smoothstep(3.0,8.0,side)*smoothstep(0.42,0.75,zone);
      float top=0.16+1.30*n*n*(0.45+zone)+tall*(0.6+3.1*n2*n);
      /* Most cells are left behind without touching the box. */
      if(min(o.y+d.y*in_,o.y+d.y*go)<top){
        float2 half_=float2(0.23+0.18*n2,0.23+0.18*hash(at+41.7));
        float2 c=cell+0.5;
        bool step_=n2>0.48&&top>0.55;
        float base=step_?top*(0.50+0.25*hash(at+63.0)):top;
        float3 lowMid=float3(c.x,base*0.5,c.y),lowH=float3(half_.x,base*0.5,half_.y);
        if(step_){
          float2 small=half_*float2(0.62,0.70),off=(half_-small)*(float2(hash(at+8.8),hash(at+3.3))*2.0-1.0)*0.8;
          float3 mid=float3(c.x+off.x,(base+top)*0.5,c.y+off.y),h=float3(small.x,(top-base)*0.5,small.y);
          if(d.y>0.0)block(o,d,m,at,lowMid,lowH,top,n,end,sum,left,first);
          block(o,d,m,at,mid,h,top,n,end,sum,left,first);
          if(d.y<=0.0)block(o,d,m,at,lowMid,lowH,top,n,end,sum,left,first);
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
    back=lerp(c,fogColor(d,tg),fog);
    /* The fog glows over the streets. */
    back+=float3(0.020,0.170,0.230)*r*fog*exp(-tg*0.05);
    if(first>39.0)first=tg;
  }
  sum+=left*back;
  return float4(min(sum,float3(6.0,6.0,6.0)),clamp(abs(1.0/first-1.0/7.0)*2.2,0.05,0.50));
}

/* Two looks per pixel smooth the thin lines. */
float4 CityScenePS(float4 p : SV_Position) : SV_Target {
  float2 uv=p.xy/S.xy,h=0.5/R.xy;
  return 0.5*(sceneAt(uv+h*float2(1.0,0.4))+sceneAt(uv-h*float2(1.0,0.4)));
}
float4 CitySceneLightPS(float4 p : SV_Position) : SV_Target { detail=1; return sceneAt(p.xy/S.xy); }
float4 CitySceneLeastPS(float4 p : SV_Position) : SV_Target { detail=2; return sceneAt(p.xy/S.xy); }
#endif
