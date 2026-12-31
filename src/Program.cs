using System;
using System.IO;
using System.Drawing;
using System.Windows.Forms;
using System.Threading;
using System.Threading.Tasks;
using System.Collections.Generic;
using System.Web.Script.Serialization;

internal sealed class ControlPanel : Form {
    readonly ComboBox month=new ComboBox(), environment=new ComboBox(), fps=new ComboBox(), screens=new ComboBox();
    readonly CheckBox particles=new CheckBox(), autoPause=new CheckBox(), startup=new CheckBox();
    readonly Button previewButton=new Button(), applyButton=new Button(), pauseButton=new Button(), stopButton=new Button();
    readonly Label status=new Label();
    readonly NotifyIcon tray=new NotifyIcon();
    readonly bool testMode;
    readonly string testPath;
    readonly Look loaded;
    WallpaperForm wallpaper, preview;
    bool paused, busy, exiting, loadingStartup,startupCancelled;
    static readonly string[] EnvIds={"auto","yoake","day","higure","night","black","bright","coldboot1","gameboot1","initial_setting","welcome1","music_1"};
    internal ControlPanel(bool test=false,string testDirectory=null) {
        testMode=test;testPath=testDirectory;loaded=test?new Look{AutoPause=false}:SettingsStore.Load();
        Text="AXI Live Wallpaper"; ClientSize=new Size(500,500);MinimumSize=new Size(516,535); MaximizeBox=false;
        StartPosition=FormStartPosition.CenterScreen;
        Font=new Font("Segoe UI",10);BackColor=Color.FromArgb(22,28,40);ForeColor=Color.White;
        Controls.Add(new Label{Text="AXI   /   LIVE WALLPAPER",Font=new Font("Segoe UI",18,FontStyle.Bold),Location=new Point(24,18),AutoSize=true});
        Controls.Add(new Label{Text="Onda XMB original · WebGL2 · entorno local",ForeColor=Color.FromArgb(171,191,212),Location=new Point(25,57),AutoSize=true});
        var table=new TableLayoutPanel{Location=new Point(24,96),Size=new Size(452,215),ColumnCount=2,RowCount=7};
        table.ColumnStyles.Add(new ColumnStyle(SizeType.Absolute,178)); table.ColumnStyles.Add(new ColumnStyle(SizeType.Percent,100));
        string[] months={"Enero","Febrero","Marzo","Abril","Mayo","Junio","Julio","Agosto","Septiembre","Octubre","Noviembre","Diciembre"};
        month.Items.AddRange(months);month.SelectedIndex=loaded.Month-1;
        environment.Items.AddRange(new object[]{"Automático","Amanecer","Día","Atardecer","Noche","Negro","Brillante","Inicio frío","Inicio juego","Configuración inicial","Bienvenida","Música"});environment.SelectedIndex=Math.Max(0,Array.IndexOf(EnvIds,loaded.Environment));
        fps.Items.AddRange(new object[]{"30 FPS","60 FPS","Nativo (refresco del monitor)"});fps.SelectedIndex=loaded.Fps==30?0:loaded.Fps==60?1:2;
        screens.Items.AddRange(new object[]{"Monitor principal","Todos los monitores (extendido)"});screens.SelectedIndex=loaded.AllScreens?1:0;
        foreach(var c in new[]{month,environment,fps,screens}){c.DropDownStyle=ComboBoxStyle.DropDownList;c.Dock=DockStyle.Fill;c.BackColor=Color.FromArgb(38,48,62);c.ForeColor=Color.White;c.FlatStyle=FlatStyle.Flat;}
        particles.Text="Polvo de luz";particles.AutoSize=true;particles.Checked=loaded.Particles;
        autoPause.Text="Pausar en pantalla completa";autoPause.AutoSize=true;autoPause.Checked=loaded.AutoPause;
        startup.Text="Abrir en la bandeja al iniciar sesión";startup.AutoSize=true;startup.Enabled=!testMode;startup.Checked=!testMode&&StartupManager.IsEnabled();
        startup.CheckedChanged+=(s,e)=>{if(loadingStartup||testMode)return;try{StartupManager.SetEnabled(startup.Checked);status.Text=startup.Checked?"Inicio automático activado.":"Inicio automático desactivado.";}catch(Exception ex){loadingStartup=true;startup.Checked=StartupManager.IsEnabled();loadingStartup=false;status.Text=ex.Message;}};
        Control[] rows={month,environment,fps,screens,particles,autoPause,startup};
        string[] labels={"Mes (color)","Momento / ambiente","Rendimiento","Pantalla","Partículas","Rendimiento en juegos","Inicio de Windows"};
        for(int i=0;i<rows.Length;i++) {
            table.RowStyles.Add(new RowStyle(SizeType.Percent,100f/rows.Length));
            table.Controls.Add(new Label{Text=labels[i],AutoSize=true,Anchor=AnchorStyles.Left},0,i);table.Controls.Add(rows[i],1,i);
        }
        Controls.Add(table);
        AddButton(previewButton,"Vista previa",24,329,140,async()=>await StartAsync(false));
        AddButton(applyButton,"Aplicar al escritorio",174,329,190,async()=>await StartAsync(true));
        AddButton(stopButton,"Detener",374,329,102,()=>{StopAll(true);return Task.CompletedTask;});stopButton.Enabled=false;
        AddButton(pauseButton,"Pausar animación",24,377,180,async()=>await TogglePauseAsync());pauseButton.Enabled=false;
        AddButton(new Button(),"Ocultar panel",215,377,150,()=>{HideToTray();return Task.CompletedTask;});
        AddButton(new Button(),"Salir",374,377,102,()=>{RequestExit();return Task.CompletedTask;});
        status.Text="Listo · cerrar con X oculta a la bandeja.";
        status.Location=new Point(24,432);status.Size=new Size(450,56);status.ForeColor=Color.FromArgb(171,191,212);Controls.Add(status);
        Icon=AppIcon(SystemInformation.IconSize);tray.Icon=AppIcon(SystemInformation.SmallIconSize);tray.Text="AXI Live Wallpaper";
        var menu=new ContextMenuStrip();
        menu.Items.Add("Mostrar controles",null,(s,e)=>RestorePanel());
        menu.Items.Add("Pausar / reanudar",null,async(s,e)=>await TogglePauseAsync());
        menu.Items.Add("Detener fondo",null,(s,e)=>StopAll(true));
        menu.Items.Add("Salir",null,(s,e)=>RequestExit());
        tray.ContextMenuStrip=menu;tray.DoubleClick+=(s,e)=>RestorePanel();tray.Visible=true;
        Resize+=(s,e)=>{if(WindowState==FormWindowState.Minimized)HideToTray();};
        FormClosing+=(s,e)=>{
            // Window close is hide-to-tray; explicit Exit or OS sign-out actually closes the app.
            if(!exiting&&e.CloseReason==CloseReason.UserClosing){e.Cancel=true;HideToTray();return;}
            StopAll(false);
        };
        FormClosed+=(s,e)=>{tray.Visible=false;tray.Dispose();menu.Dispose();};
    }
    static Icon AppIcon(Size size) {
        using(var ico=typeof(ControlPanel).Assembly.GetManifestResourceStream("axi.ico"))return new Icon(ico,size);
    }
    void AddButton(Button b,string text,int x,int y,int width,Func<Task> click) {
        b.Text=text;b.Location=new Point(x,y);b.Size=new Size(width,36);b.FlatStyle=FlatStyle.Flat;
        b.BackColor=Color.FromArgb(text=="Aplicar al escritorio"?32:44,text=="Aplicar al escritorio"?92:56,text=="Aplicar al escritorio"?144:74);
        b.ForeColor=Color.White;b.Click+=async(s,e)=>{try {await click();}catch(Exception ex){status.Text=ex.Message;}};
        Controls.Add(b);
    }
    void HideToTray(){if(preview!=null&&!preview.IsDisposed)preview.Close();Hide();}
    internal void RestorePanel(){Show();WindowState=FormWindowState.Normal;Activate();}
    internal void RequestExit(){exiting=true;Close();}
    Look Settings(bool applyOnLogin=true) {
        return new Look{Month=month.SelectedIndex+1,Environment=EnvIds[environment.SelectedIndex],Particles=particles.Checked,Fps=fps.SelectedIndex==0?30:fps.SelectedIndex==1?60:0,AllScreens=screens.SelectedIndex==1,AutoPause=autoPause.Checked,ApplyOnLogin=applyOnLogin};
    }
    void SaveDesired(bool apply) {if(!testMode)SettingsStore.Save(Settings(apply));}
    string Profile { get {return testMode?Path.Combine(testPath,"WebView2"):Path.Combine(SettingsStore.Root,"WebView2");} }
    internal async Task StartInTrayAsync() {
        // The controller is deliberately never made visible at sign-in.
        var h=Handle;
        if(loaded.ApplyOnLogin){
            // After a cold login, Explorer may not have created its WorkerW yet.
            // Probe read-only until available; do not repeatedly create windows on renderer failure.
            string reason=null;bool available=false;
            for(int i=0;i<30&&!exiting&&!IsDisposed&&!startupCancelled;i++){
                if(wallpaper!=null||busy)return;
                try{NativeDesktop.Probe();available=true;break;}
                catch(Exception e){reason=e.Message;await Task.Delay(2000);}
            }
            if(exiting||IsDisposed||startupCancelled)return;
            if(available)await StartAsync(true);
            else status.Text="Explorer aún no ofrece capa de fondo: "+reason;
        }
        if(wallpaper==null&&loaded.ApplyOnLogin&&!testMode)tray.ShowBalloonTip(3500,"AXI Live Wallpaper",status.Text,ToolTipIcon.Warning);
    }
    async Task StartAsync(bool desktop) {
        if(busy)return; busy=true;previewButton.Enabled=false;applyButton.Enabled=false;
        WallpaperForm form=null;
        try {
            if(desktop)StopAll(false); else if(preview!=null&&!preview.IsDisposed)preview.Close();
            form=new WallpaperForm(Settings(),desktop,Profile,testMode);
            if(desktop)wallpaper=form;else preview=form;
            form.Failed+=reason=>{if(!IsDisposed)status.Text="Renderer: "+reason;};
            var own=form;
            form.FormClosed+=(s,e)=>{
                if(wallpaper==own){wallpaper=null;paused=false;pauseButton.Enabled=false;stopButton.Enabled=preview!=null;status.Text=own.Failure??"Escritorio restaurado (solo se cerró nuestra capa).";}
                if(preview==own){preview=null;stopButton.Enabled=wallpaper!=null;}
            };
            status.Text="Iniciando renderer original...";
            await form.StartAsync();
            status.Text=desktop?"Activo detrás de los iconos · X/minimizar conserva el fondo.":"Vista previa activa (el fondo del escritorio no cambia).";
            stopButton.Enabled=true;pauseButton.Enabled=desktop;
            if(desktop){try{SaveDesired(true);}catch(Exception ex){status.Text="Fondo activo; no se guardaron ajustes: "+ex.Message;}}
        }catch(Exception e){if(form!=null&&!form.IsDisposed)form.Close();status.Text="No activado: "+e.Message;}
        finally {busy=false;if(!IsDisposed){previewButton.Enabled=true;applyButton.Enabled=true;}}
    }
    void StopAll(bool remember) {
        if(remember)startupCancelled=true;
        if(preview!=null&&!preview.IsDisposed)preview.Close();preview=null;
        if(wallpaper!=null&&!wallpaper.IsDisposed)wallpaper.Close();wallpaper=null;
        paused=false;pauseButton.Text="Pausar animación";pauseButton.Enabled=false;stopButton.Enabled=false;
        if(!IsDisposed)status.Text="Detenido · el fondo original se mantiene.";
        if(remember){try{SaveDesired(false);}catch(Exception e){status.Text="Detenido; no se guardaron ajustes: "+e.Message;}}
    }
    async Task TogglePauseAsync() {
        if(wallpaper==null||wallpaper.IsDisposed)return;paused=!paused;
        await wallpaper.SetPausedAsync(paused);pauseButton.Text=paused?"Reanudar animación":"Pausar animación";
        status.Text=paused?"Pausado":"Activo · pausa automática según los ajustes";
    }
    internal async Task<string> TrayProofAsync() {
        if(!testMode||Visible)throw new InvalidOperationException("La prueba debe iniciar oculta.");
        await StartInTrayAsync();
        if(Visible||wallpaper==null||wallpaper.IsDisposed)throw new InvalidOperationException("El arranque oculto no conservó la capa.");
        IntPtr h=wallpaper.Handle;
        string original=wallpaper.NativeEvidence();
        RestorePanel();if(!Visible)throw new InvalidOperationException("No se pudo restaurar desde bandeja.");
        int n=Program.Frames(await wallpaper.StatusAsync());
        Close(); // exercises the exact same UserClosing handler as the title-bar X
        await Task.Delay(700);
        if(Visible||IsDisposed||wallpaper==null||wallpaper.Handle!=h)throw new InvalidOperationException("Cerrar con X destruyó la capa o el panel.");
        int m=Program.Frames(await wallpaper.StatusAsync());if(m<=n)throw new InvalidOperationException("Animación no siguió al ocultar.");
        RestorePanel();if(!Visible||wallpaper.Handle!=h)throw new InvalidOperationException("No se restauró la misma capa.");
        await TogglePauseAsync();await Task.Delay(250);int p=Program.Frames(await wallpaper.StatusAsync());await Task.Delay(400);int p2=Program.Frames(await wallpaper.StatusAsync());
        if(p!=p2)throw new InvalidOperationException("Pausa desde menú/dispositivo no fue estable.");
        await TogglePauseAsync();await Task.Delay(500);int q=Program.Frames(await wallpaper.StatusAsync());
        if(q<=p2)throw new InvalidOperationException("Fallo al reanudar.");
        return "arranque en bandeja=PASS\r\ncerrar X conserva misma ventana=PASS\r\nrestaurar desde bandeja=PASS\r\nframes oculto="+n+"->"+m+"\r\npausa="+p+","+p2+"\r\nreanudar="+q+"\r\n"+original;
    }
}

internal static class Program {
    [STAThread] static void Main(string[] args) {
        if(Array.IndexOf(args,"--register-startup")>=0||Array.IndexOf(args,"--unregister-startup")>=0) {
            try{StartupManager.SetEnabled(Array.IndexOf(args,"--register-startup")>=0);Environment.ExitCode=0;}
            catch(Exception){Environment.ExitCode=1;}return;
        }
        Application.EnableVisualStyles();Application.SetCompatibleTextRenderingDefault(false);
        bool test=Array.IndexOf(args,"--self-test")>=0||Array.IndexOf(args,"--desktop-self-test")>=0||Array.IndexOf(args,"--tray-self-test")>=0;
        if(test){
            var ctx=new ApplicationContext();var timer=new System.Windows.Forms.Timer{Interval=10};
            timer.Tick+=async(s,e)=>{
                timer.Stop();timer.Dispose();
                if(Array.IndexOf(args,"--tray-self-test")>=0)await TrayTestAsync();
                else await SelfTestAsync(Array.IndexOf(args,"--desktop-self-test")>=0);
                ctx.ExitThread();
            };
            timer.Start();Application.Run(ctx);return;
        }
        bool launchTray=Array.IndexOf(args,"--tray")>=0;
        using(var mutex=new Mutex(true,"Local\\AxiLiveWallpaper.Singleton",out var first)){
            if(!first){if(!launchTray)MessageBox.Show("AXI Live Wallpaper ya está abierto (bandeja del sistema).","AXI",MessageBoxButtons.OK,MessageBoxIcon.Information);return;}
            var panel=new ControlPanel();
            if(launchTray){
                var context=new ApplicationContext();
                panel.FormClosed+=(s,e)=>context.ExitThread();
                var start=new System.Windows.Forms.Timer{Interval=1500};
                start.Tick+=async(s,e)=>{start.Stop();start.Dispose();await panel.StartInTrayAsync();};
                start.Start();Application.Run(context);
            }else Application.Run(panel);
        }
    }
    static int PixelsChanged(string a,string b) {
        using(var x=new Bitmap(a))using(var y=new Bitmap(b)) {
            if(x.Size!=y.Size)return -1;
            int n=0;for(int yy=0;yy<x.Height;yy+=8)for(int xx=0;xx<x.Width;xx+=8)if(x.GetPixel(xx,yy).ToArgb()!=y.GetPixel(xx,yy).ToArgb())n++;
            return n;
        }
    }
    static Dictionary<string,object> Parse(string s){return new JavaScriptSerializer().Deserialize<Dictionary<string,object>>(s);}
    internal static int Frames(string s){return Convert.ToInt32(Parse(s)["frames"]);}
    static double Number(string s,string field){return Convert.ToDouble(Parse(s)[field]);}
    static async Task<string> WaitRevealAsync(WallpaperForm form,double target) {
        var sw=System.Diagnostics.Stopwatch.StartNew();
        while(sw.ElapsedMilliseconds<8000){var status=await form.StatusAsync();if(Number(status,"reveal")>=target)return status;await Task.Delay(28);}
        throw new TimeoutException("No se alcanzó la fase de entrada");
    }
    static string TestPath(string kind) {
        string p=Path.Combine(AppDomain.CurrentDomain.BaseDirectory,"tests",kind+"-"+DateTime.UtcNow.ToString("yyyyMMdd-HHmmssfff"));
        Directory.CreateDirectory(p);return p;
    }
    static async Task TrayTestAsync(){
        string path=TestPath("tray");ControlPanel panel=null;
        try{
            panel=new ControlPanel(true,path);
            string proof=await panel.TrayProofAsync();
            panel.RequestExit();
            if(!panel.IsDisposed)throw new InvalidOperationException("La salida explícita no cerró el panel.");
            File.WriteAllText(Path.Combine(path,"result.txt"),"PASS\r\n"+proof+"\r\nsalida explícita=PASS\r\n");
        }catch(Exception e){if(panel!=null&&!panel.IsDisposed)panel.RequestExit();File.WriteAllText(Path.Combine(path,"result.txt"),"FAIL\r\n"+e.ToString());}
    }
    static async Task SelfTestAsync(bool desktop) {
        string path=TestPath(desktop?"desktop":"preview");
        string log=Path.Combine(path,"result.txt");WallpaperForm form=null;
        try {
            form=new WallpaperForm(new Look{AutoPause=false},desktop,Path.Combine(path,"WebView2"),true);
            await form.StartAsync(); string state0=await form.StatusAsync();
            await Task.Delay(100);
            string early=await form.StatusAsync();
            if(Number(early,"plate")<=0||Number(early,"plate")>=1||Number(early,"reveal")!=0)
                throw new InvalidOperationException("No se muestreó el fade inicial de la placa.");
            await form.CaptureAsync(Path.Combine(path,"entrada-01-placa.png"));
            string mid=await WaitRevealAsync(form,0.44);
            string proof=await form.EntranceProofAsync();
            if(Number(proof,"left")!=0||Number(proof,"right")<=20||Number(proof,"reveal")>=0.58)
                throw new InvalidOperationException("El mask lateral no fue right-to-left: "+proof);
            await form.CaptureAsync(Path.Combine(path,"entrada-02-lateral.png"));
            string end=await WaitRevealAsync(form,1);
            if(Number(end,"plate")!=1)throw new InvalidOperationException("La placa no completó la entrada.");
            await form.CaptureAsync(Path.Combine(path,"entrada-03-completa.png"));
            string a=Path.Combine(path,"frame-a.png"),b=Path.Combine(path,"frame-b.png");
            await form.CaptureAsync(a);string stateA=await form.StatusAsync();
            await Task.Delay(1200);await form.CaptureAsync(b);string stateB=await form.StatusAsync();
            int changed=PixelsChanged(a,b);
            if(changed<=20||Frames(stateB)<=Frames(stateA))throw new InvalidOperationException("La animación no cambió cuadros visibles.");
            await form.SetPausedAsync(true); await Task.Delay(200);int pauseA=Frames(await form.StatusAsync());
            await Task.Delay(400);int pauseB=Frames(await form.StatusAsync());
            if(pauseA!=pauseB)throw new InvalidOperationException("Pausa no detuvo fotogramas.");
            await form.SetPausedAsync(false); await Task.Delay(500);int resumed=Frames(await form.StatusAsync());
            if(resumed<=pauseB)throw new InvalidOperationException("Reanudación no avanzó.");
            string native=form.NativeEvidence();form.Close();form=null;
            File.WriteAllText(log,"PASS\r\n"+native+"\r\nstate0="+state0+"\r\nentrada-placa="+early+"\r\nentrada-lateral="+mid+"\r\nprueba-shader="+proof+"\r\nentrada-completa="+end+"\r\nstateA="+stateA+"\r\nstateB="+stateB+"\r\nchanged_samples="+changed+"\r\npaused="+pauseA+","+pauseB+"\r\nresumed="+resumed+"\r\nclosed=true\r\n");
        }catch(Exception e){if(form!=null&&!form.IsDisposed)form.Close();File.WriteAllText(log,"FAIL\r\n"+e.ToString());}
    }
}
