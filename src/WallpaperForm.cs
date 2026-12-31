using System;
using System.IO;
using System.Drawing;
using System.Windows.Forms;
using System.Threading.Tasks;
using System.Web.Script.Serialization;
using Microsoft.Web.WebView2.Core;
using Microsoft.Web.WebView2.WinForms;

internal sealed class Look {
    public int Month=9, Fps=60;
    public string Environment="night";
    public bool Particles, AllScreens, AutoPause=true, ApplyOnLogin=true;
    public Rectangle Bounds { get { return AllScreens?SystemInformation.VirtualScreen:Screen.PrimaryScreen.Bounds; } }
    public string Query { get { return "?month="+Month+"&environment="+Uri.EscapeDataString(Environment)+"&particles="+(Particles?"1":"0")+"&fps="+Fps; } }
}
internal sealed class WallpaperForm : Form {
    readonly Look look;
    readonly bool desktop, test;
    readonly string profile;
    readonly WebView2 web;
    readonly TaskCompletionSource<bool> ready=new TaskCompletionSource<bool>();
    readonly JavaScriptSerializer json=new JavaScriptSerializer();
    DesktopTarget target;
    Timer watchdog;
    bool userPause, appliedPause, closing;
    Rectangle lastBounds;
    internal string Failure {get; private set;}
    internal event Action<string> Failed;
    internal WallpaperForm(Look l,bool desktopMode,string userData,bool testMode=false) {
        look=l; desktop=desktopMode; profile=userData; test=testMode;
        Text=desktop?"AXI Live Wallpaper":"AXI XMB - Vista previa";
        BackColor=Color.Black;
        FormBorderStyle=desktop?FormBorderStyle.None:FormBorderStyle.Sizable;
        StartPosition=desktop?FormStartPosition.Manual:FormStartPosition.CenterScreen;
        ShowInTaskbar=!desktop;
        if(desktop) Bounds=look.Bounds; else ClientSize=new Size(960,540);
        web=new WebView2();
        web.Dock=DockStyle.Fill;
        web.DefaultBackgroundColor=BackColor;
        web.TabStop=!desktop;
        Controls.Add(web);
        FormClosed+=(s,e)=>{closing=true;if(watchdog!=null){watchdog.Stop();watchdog.Dispose();}web.Dispose();};
    }
    protected override bool ShowWithoutActivation { get { return desktop; } }
    protected override CreateParams CreateParams {
        get { var cp=base.CreateParams; if(desktop) cp.ExStyle|=unchecked((int)(0x08000000|0x80|0x20));return cp; }
    }
    internal async Task StartAsync() {
        if(desktop) {
            target=NativeDesktop.Probe(); lastBounds=look.Bounds;
            NativeDesktop.Attach(Handle,target,lastBounds);
            Show();
            // Show() might adjust z-order. Re-apply and verify immediately, never reposition another window.
            NativeDesktop.Position(Handle,target,lastBounds);
            NativeDesktop.Validate(Handle,target);
        } else Show();
        Directory.CreateDirectory(profile);
        var env=await CoreWebView2Environment.CreateAsync(null,profile);
        await web.EnsureCoreWebView2Async(env);
        if(closing)throw new OperationCanceledException();
        var core=web.CoreWebView2;
        core.Settings.AreDevToolsEnabled=false;
        core.Settings.AreDefaultContextMenusEnabled=false;
        core.Settings.AreBrowserAcceleratorKeysEnabled=false;
        core.Settings.IsStatusBarEnabled=false;
        core.Settings.IsZoomControlEnabled=false;
        core.Settings.IsGeneralAutofillEnabled=false;
        core.Settings.IsPasswordAutosaveEnabled=false;
        core.Settings.AreHostObjectsAllowed=false;
        core.SetVirtualHostNameToFolderMapping("axi-wallpaper.local",Path.Combine(AppDomain.CurrentDomain.BaseDirectory,"content"),CoreWebView2HostResourceAccessKind.Deny);
        core.NavigationStarting+=(s,e)=>{ if(!Allowed(e.Uri))e.Cancel=true; };
        core.NewWindowRequested+=(s,e)=>{e.Handled=true;};
        core.PermissionRequested+=(s,e)=>{e.State=CoreWebView2PermissionState.Deny;};
        core.DownloadStarting+=(s,e)=>{e.Cancel=true;};
        core.AddWebResourceRequestedFilter("*",CoreWebView2WebResourceContext.All);
        core.WebResourceRequested+=(s,e)=>{
            if(!Allowed(e.Request.Uri)) e.Response=core.Environment.CreateWebResourceResponse(null,403,"Blocked by offline wallpaper host","");
        };
        core.ProcessFailed+=(s,e)=>RaiseFailure("WebView2: "+e.ProcessFailedKind);
        core.WebMessageReceived+=(s,e)=>{
            if(!Allowed(e.Source))return;
            try {
                var info=json.Deserialize<System.Collections.Generic.Dictionary<string,object>>(e.TryGetWebMessageAsString());
                var kind=info["kind"] as string;
                if(kind=="ready")ready.TrySetResult(true);
                if(kind=="error"){var reason=Convert.ToString(info["message"]);ready.TrySetException(new InvalidOperationException(reason));RaiseFailure(reason);}
            } catch(Exception) {/* Ignore non-protocol local messages. */}
        };
        core.NavigationCompleted+=(s,e)=>{if(!e.IsSuccess)ready.TrySetException(new InvalidOperationException("No se pudo cargar el renderer local: "+e.WebErrorStatus));};
        web.Source=new Uri("https://axi-wallpaper.local/index.html"+look.Query+(test?"&test=1":""));
        if(await Task.WhenAny(ready.Task,Task.Delay(16000))!=ready.Task)
            throw new TimeoutException("El renderer no confirmó WebGL2 en 16 segundos.");
        await ready.Task;
        if(desktop) {
            NativeDesktop.Validate(Handle,target);
            watchdog=new Timer();watchdog.Interval=1000;
            watchdog.Tick+=async(s,e)=>{
                try {
                    NativeDesktop.Validate(Handle,target);
                    var b=look.Bounds;
                    if(b!=lastBounds){NativeDesktop.Position(Handle,target,b);lastBounds=b;}
                    await UpdatePauseAsync();
                } catch(Exception ex){RaiseFailure(ex.Message);}
            };
            watchdog.Start();
        }
    }
    static bool Allowed(string address) {
        Uri u;
        return Uri.TryCreate(address,UriKind.Absolute,out u)&&u.Scheme=="https"&&u.Host=="axi-wallpaper.local"&&u.IsDefaultPort;
    }
    void RaiseFailure(string message) {
        if(closing||Failure!=null)return;
        Failure=message;ready.TrySetException(new InvalidOperationException(message));
        var notify=Failed;if(notify!=null)notify(message);
        if(desktop&&!IsDisposed) BeginInvoke(new Action(()=>{if(!IsDisposed)Close();}));
    }
    async Task UpdatePauseAsync() {
        if(closing||web.CoreWebView2==null)return;
        bool should=userPause||(desktop&&look.AutoPause&&NativeDesktop.IsFullscreenOther(look.Bounds));
        if(should==appliedPause)return;
        appliedPause=should;
        await web.CoreWebView2.ExecuteScriptAsync("window.wallpaperPause("+ (should?"true":"false") +")");
    }
    internal async Task SetPausedAsync(bool paused) { userPause=paused; await UpdatePauseAsync(); }
    internal async Task<string> StatusAsync() {
        if(web.CoreWebView2==null)throw new InvalidOperationException("Renderer no inicializado");
        return await web.CoreWebView2.ExecuteScriptAsync("window.wallpaperStatus()");
    }
    internal async Task<string> EntranceProofAsync() {
        if(!test)throw new InvalidOperationException("Herramienta solo de prueba");
        return await web.CoreWebView2.ExecuteScriptAsync("window.wallpaperEntranceProof()");
    }
    internal async Task CaptureAsync(string path) {
        using(var stream=new FileStream(path,FileMode.CreateNew,FileAccess.Write))
            await web.CoreWebView2.CapturePreviewAsync(CoreWebView2CapturePreviewImageFormat.Png,stream);
    }
    internal string NativeEvidence() { return desktop?NativeDesktop.Description(Handle,target):"PREVIEW: no se modificó el escritorio"; }
}
