using System;
using System.Drawing;
using System.Runtime.InteropServices;
using System.Text;
using System.Windows.Forms;
using System.Collections.Generic;

internal sealed class DesktopTarget {
    public IntPtr Parent, Icons, Worker;
    public bool Modern;
    public string Strategy { get { return Modern ? "Progman / entre iconos y WorkerW" : "WorkerW separado"; } }
}
internal static class NativeDesktop {
    const uint GW_HWNDNEXT=2, GW_CHILD=5;
    const int GWL_STYLE=-16,GWL_EXSTYLE=-20;
    const uint WS_CHILD=0x40000000, WS_POPUP=0x80000000, WS_CAPTION=0x00C00000, WS_THICKFRAME=0x00040000;
    const uint WS_EX_LAYERED=0x00080000, WS_EX_TRANSPARENT=0x20, WS_EX_TOOLWINDOW=0x80, WS_EX_NOACTIVATE=0x08000000, WS_EX_APPWINDOW=0x40000;
    const uint SWP_NOACTIVATE=0x0010, SWP_FRAMECHANGED=0x0020, SWP_NOOWNERZORDER=0x0200;
    [StructLayout(LayoutKind.Sequential)] internal struct WinRect { public int Left,Top,Right,Bottom; }
    [StructLayout(LayoutKind.Sequential)] internal struct WinPoint { public int X,Y; }
    internal delegate bool EnumProc(IntPtr h, IntPtr p);
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] internal static extern IntPtr FindWindow(string cls,string title);
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern IntPtr FindWindowEx(IntPtr parent,IntPtr after,string cls,string title);
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern int GetClassName(IntPtr h,StringBuilder name,int n);
    [DllImport("user32.dll")] static extern IntPtr GetWindow(IntPtr h,uint command);
    [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc fn,IntPtr p);
    [DllImport("user32.dll")] internal static extern bool IsWindow(IntPtr h);
    [DllImport("user32.dll")] internal static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll")] static extern IntPtr GetParent(IntPtr h);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h,out uint pid);
    [DllImport("user32.dll",EntryPoint="GetWindowLongPtrW",SetLastError=true)] static extern IntPtr GetWindowLongPtr(IntPtr h,int index);
    [DllImport("user32.dll",EntryPoint="SetWindowLongPtrW",SetLastError=true)] static extern IntPtr SetWindowLongPtr(IntPtr h,int index,IntPtr value);
    [DllImport("user32.dll",SetLastError=true)] static extern IntPtr SetParent(IntPtr h,IntPtr parent);
    [DllImport("user32.dll",SetLastError=true)] static extern bool SetWindowPos(IntPtr h,IntPtr after,int x,int y,int w,int he,uint flags);
    [DllImport("user32.dll",SetLastError=true)] static extern bool SetLayeredWindowAttributes(IntPtr h,uint key,byte alpha,uint flags);
    [DllImport("user32.dll")] static extern bool ScreenToClient(IntPtr h,ref WinPoint point);
    [DllImport("user32.dll")] internal static extern bool GetWindowRect(IntPtr h,out WinRect rect);
    [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
    [DllImport("kernel32.dll")] static extern void SetLastError(uint code);
    static string ClassName(IntPtr h) { var b=new StringBuilder(128);GetClassName(h,b,b.Capacity);return b.ToString(); }
    static uint Pid(IntPtr h) { uint pid;GetWindowThreadProcessId(h,out pid);return pid; }
    static bool IsBefore(IntPtr parent,IntPtr first,IntPtr second) {
        bool saw=false;
        for(var c=GetWindow(parent,GW_CHILD); c!=IntPtr.Zero;c=GetWindow(c,GW_HWNDNEXT)) {
            if(c==first) saw=true;
            if(c==second) return saw;
        }
        return false;
    }
    static uint Style(IntPtr h,int index) { return unchecked((uint)GetWindowLongPtr(h,index).ToInt64()); }
    static void SetStyle(IntPtr h,int index,uint style) {
        SetLastError(0);var prev=SetWindowLongPtr(h,index,new IntPtr(unchecked((long)style)));
        if(prev==IntPtr.Zero && Marshal.GetLastWin32Error()!=0) throw new InvalidOperationException("SetWindowLongPtr: "+Marshal.GetLastWin32Error());
    }
    internal static DesktopTarget Probe() {
        var pg=FindWindow("Progman",null);
        if(pg==IntPtr.Zero) throw new InvalidOperationException("Explorer no proporciona Progman. No se toca el escritorio.");
        var icons=FindWindowEx(pg,IntPtr.Zero,"SHELLDLL_DefView",null);
        var worker=FindWindowEx(pg,IntPtr.Zero,"WorkerW",null);
        if(icons!=IntPtr.Zero && worker!=IntPtr.Zero && Pid(icons)==Pid(pg) && Pid(worker)==Pid(pg) && IsBefore(pg,icons,worker))
            return new DesktopTarget{Parent=pg,Icons=icons,Worker=worker,Modern=true};
        // Legacy layout only: an existing top-level WorkerW immediately below the icons owner.
        // We intentionally never send Progman the undocumented 0x052C message, nor modify Explorer.
        IntPtr legacy=IntPtr.Zero;
        EnumWindows((h,p)=>{
            IntPtr iv=FindWindowEx(h,IntPtr.Zero,"SHELLDLL_DefView",null);
            if(iv==IntPtr.Zero || Pid(iv)!=Pid(pg) || Pid(h)!=Pid(pg)) return true;
            IntPtr next=GetWindow(h,GW_HWNDNEXT);
            if(next!=IntPtr.Zero && ClassName(next)=="WorkerW" && Pid(next)==Pid(pg) &&
               FindWindowEx(next,IntPtr.Zero,"SHELLDLL_DefView",null)==IntPtr.Zero) {
                legacy=next; return false;
            }
            return true;
        },IntPtr.Zero);
        if(legacy!=IntPtr.Zero) return new DesktopTarget{Parent=legacy,Worker=legacy,Icons=IntPtr.Zero,Modern=false};
        throw new InvalidOperationException("No se encontró una capa de fondo separada segura. Usa Vista previa. No se ha modificado Explorer.");
    }
    internal static void Attach(IntPtr hwnd,DesktopTarget target,Rectangle bounds) {
        if(!IsWindow(hwnd)||!IsWindow(target.Parent)||Pid(hwnd)!=(uint)System.Diagnostics.Process.GetCurrentProcess().Id)
            throw new InvalidOperationException("Ventana propia o capa del escritorio no disponible.");
        uint style=(Style(hwnd,GWL_STYLE)|WS_CHILD)&~(WS_POPUP|WS_CAPTION|WS_THICKFRAME);
        uint ex=(Style(hwnd,GWL_EXSTYLE)|WS_EX_TOOLWINDOW|WS_EX_NOACTIVATE|WS_EX_TRANSPARENT)&~WS_EX_APPWINDOW;
        if(target.Modern) ex|=WS_EX_LAYERED;
        SetStyle(hwnd,GWL_STYLE,style);SetStyle(hwnd,GWL_EXSTYLE,ex);
        SetLastError(0);IntPtr old=SetParent(hwnd,target.Parent);
        int error=Marshal.GetLastWin32Error();
        if((old==IntPtr.Zero&&error!=0)||GetParent(hwnd)!=target.Parent)
            throw new InvalidOperationException("No se pudo incrustar nuestra ventana ("+error+").");
        if(target.Modern && !SetLayeredWindowAttributes(hwnd,0,255,2))
            throw new InvalidOperationException("No se pudo preparar la capa opaca propia del fondo.");
        Position(hwnd,target,bounds);
        Validate(hwnd,target);
    }
    internal static void Position(IntPtr hwnd,DesktopTarget target,Rectangle bounds) {
        if(!IsWindow(target.Parent)||GetParent(hwnd)!=target.Parent) throw new InvalidOperationException("Explorer cambió; el fondo se detiene.");
        var pt=new WinPoint{X=bounds.Left,Y=bounds.Top};
        if(!ScreenToClient(target.Parent,ref pt)) throw new InvalidOperationException("No se pudo medir el escritorio.");
        IntPtr z=target.Modern?target.Icons:IntPtr.Zero; // HWND_TOP within the isolated legacy WorkerW
        if(!SetWindowPos(hwnd,z,pt.X,pt.Y,bounds.Width,bounds.Height,SWP_NOACTIVATE|SWP_FRAMECHANGED|SWP_NOOWNERZORDER))
            throw new InvalidOperationException("No se pudo colocar la ventana del fondo.");
    }
    internal static void Validate(IntPtr hwnd,DesktopTarget target) {
        if(!IsWindow(hwnd)||!IsWindow(target.Parent)||GetParent(hwnd)!=target.Parent || (Style(hwnd,GWL_STYLE)&WS_CHILD)==0)
            throw new InvalidOperationException("Se perdió la capa del escritorio; se cerrará solo nuestro fondo.");
        if(target.Modern && (!IsWindow(target.Icons)||!IsWindow(target.Worker)||!IsBefore(target.Parent,target.Icons,hwnd)||!IsBefore(target.Parent,hwnd,target.Worker)))
            throw new InvalidOperationException("Orden de capas no válido; se cerrará solo nuestro fondo para proteger los iconos.");
    }
    internal static string Description(IntPtr hwnd,DesktopTarget t) {
        Validate(hwnd,t);
        WinRect r;GetWindowRect(hwnd,out r);
        return "estrategia="+t.Strategy+"; hwnd="+hwnd+"; parent="+t.Parent+"; icons="+t.Icons+"; worker="+t.Worker+"; child=true; order=PASS; visible="+IsWindowVisible(hwnd)+"; rect="+r.Left+","+r.Top+","+r.Right+","+r.Bottom;
    }
    internal static bool IsFullscreenOther(Rectangle bounds) {
        var h=GetForegroundWindow(); if(h==IntPtr.Zero||!IsWindowVisible(h)) return false;
        if(Pid(h)==(uint)System.Diagnostics.Process.GetCurrentProcess().Id) return false;
        string c=ClassName(h);
        if(c=="Progman"||c=="WorkerW"||c=="Shell_TrayWnd"||c=="SHELLDLL_DefView") return false;
        WinRect r;
        if(!GetWindowRect(h,out r))return false;
        return r.Left<=bounds.Left+2 && r.Top<=bounds.Top+2 && r.Right>=bounds.Right-2 && r.Bottom>=bounds.Bottom-2;
    }
}
