using System;
using System.IO;
using System.Collections.Generic;
using System.Web.Script.Serialization;
using Microsoft.Win32;

internal static class StartupManager {
    const string KeyName=@"Software\Microsoft\Windows\CurrentVersion\Run";
    internal const string ValueName="AXI Live Wallpaper";
    internal static string Command { get {return "\""+System.Windows.Forms.Application.ExecutablePath+"\" --tray";} }
    internal static string Read() {using(var k=Registry.CurrentUser.OpenSubKey(KeyName,false)){return k==null?null:k.GetValue(ValueName)as string;}}
    internal static bool IsEnabled() {return String.Equals(Read(),Command,StringComparison.OrdinalIgnoreCase);}
    internal static void SetEnabled(bool enable){
        using(var k=Registry.CurrentUser.CreateSubKey(KeyName)){
            if(k==null)throw new InvalidOperationException("No se pudo acceder al inicio de sesión del usuario.");
            object existing=k.GetValue(ValueName);
            if(existing!=null && !String.Equals(existing as string,Command,StringComparison.OrdinalIgnoreCase))
                throw new InvalidOperationException("Hay otra entrada AXI Live Wallpaper con una ruta distinta. No se toca.");
            if(enable){if(existing==null)k.SetValue(ValueName,Command,RegistryValueKind.String);}
            else if(existing!=null)k.DeleteValue(ValueName,false);
        }
        if(IsEnabled()!=enable)throw new InvalidOperationException("No se pudo verificar el ajuste de inicio automático.");
    }
}
internal static class SettingsStore {
    internal static readonly string Root=Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),"AxiLiveWallpaper");
    static readonly string PathName=Path.Combine(Root,"settings.json");
    static readonly JavaScriptSerializer Json=new JavaScriptSerializer();
    static readonly HashSet<string> Environments=new HashSet<string>{"auto","yoake","day","higure","night","black","bright","coldboot1","gameboot1","initial_setting","welcome1","music_1"};
    static T Read<T>(Dictionary<string,object> map,string key,T fallback){
        object value;
        return map.TryGetValue(key,out value)&&value is T?(T)value:fallback;
    }
    internal static Look Load() {
        var next=new Look();
        if(!File.Exists(PathName))return next;
        try{
            var m=Json.Deserialize<Dictionary<string,object>>(File.ReadAllText(PathName));
            next.Month=Math.Max(1,Math.Min(12,Read(m,"month",9)));
            string env=Read(m,"environment","night");next.Environment=Environments.Contains(env)?env:"night";
            int fps=Read(m,"fps",60);next.Fps=(fps==0||fps==30||fps==60)?fps:60;
            next.Particles=Read(m,"particles",false);next.AllScreens=Read(m,"allScreens",false);next.AutoPause=Read(m,"autoPause",true);
            next.ApplyOnLogin=Read(m,"applyOnLogin",true);
        }catch(Exception){return new Look();}
        return next;
    }
    internal static void Save(Look look) {
        Directory.CreateDirectory(Root);
        var m=new Dictionary<string,object>{
            {"month",look.Month},{"environment",look.Environment},{"fps",look.Fps},{"particles",look.Particles},
            {"allScreens",look.AllScreens},{"autoPause",look.AutoPause},{"applyOnLogin",look.ApplyOnLogin}};
        string temp=PathName+"."+Guid.NewGuid().ToString("N")+".tmp";
        File.WriteAllText(temp,Json.Serialize(m),new System.Text.UTF8Encoding(false));
        if(File.Exists(PathName))File.Replace(temp,PathName,null);else File.Move(temp,PathName);
    }
}
