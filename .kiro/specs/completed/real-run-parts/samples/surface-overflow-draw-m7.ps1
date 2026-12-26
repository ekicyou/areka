param([string]$Root,[switch]$Check)
$ErrorActionPreference='Stop'
Add-Type -ReferencedAssemblies System.Windows.Forms,System.Drawing -TypeDefinition @"
using System; using System.IO; using System.Threading; using System.Drawing; using System.Windows.Forms;
using System.Diagnostics; using System.Runtime.InteropServices; using System.Collections.Specialized;
public class Quiet : Form {
  public string Tag2; public static object L=new object();
  public static void Log(string s){ lock(L){ Console.WriteLine(s); Console.Out.Flush(); } }
  public Quiet(string t, Rectangle r, Color c){ Tag2=t; FormBorderStyle=FormBorderStyle.None; StartPosition=FormStartPosition.Manual; AutoScaleMode=AutoScaleMode.None; Bounds=r; BackColor=c; TopMost=true; ShowInTaskbar=false; }
  protected override bool ShowWithoutActivation { get { return true; } }
  protected override CreateParams CreateParams { get { var p=base.CreateParams; p.ExStyle|=0x08000000; return p; } }
  protected override void WndProc(ref Message m){ if(m.Msg==0x21){ m.Result=(IntPtr)3; return; } base.WndProc(ref m); }
}
public class M7 {
  [DllImport("user32.dll")] static extern bool SetProcessDpiAwarenessContext(IntPtr v);
  [DllImport("user32.dll")] static extern bool GetCursorPos(out POINT p);
  [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(POINT p);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out int pid);
  [DllImport("user32.dll")] static extern int GetSystemMetrics(int i);
  [DllImport("user32.dll",SetLastError=true)] static extern uint SendInput(uint n, INPUT[] i, int s);
  public struct POINT { public int X,Y; }
  [StructLayout(LayoutKind.Sequential)] struct MI { public int dx,dy; public uint d,f,t; public IntPtr e; }
  [StructLayout(LayoutKind.Sequential)] struct INPUT { public uint type; public MI mi; }
  static int spec; static bool down;
  static void Send(int x,int y,uint f){
    int vx=GetSystemMetrics(76),vy=GetSystemMetrics(77),vw=GetSystemMetrics(78),vh=GetSystemMetrics(79);
    var i=new INPUT(); i.mi.dx=(int)((((long)(x-vx))*65536+vw-1)/vw); i.mi.dy=(int)((((long)(y-vy))*65536+vh-1)/vh);
    i.mi.f=f|0x0001|0x8000|0x4000; if(SendInput(1,new[]{i},Marshal.SizeOf(typeof(INPUT)))!=1) throw new Exception("SendInput refused"); }
  static string Under(int x,int y){ POINT p; p.X=x;p.Y=y; int pid; GetWindowThreadProcessId(WindowFromPoint(p),out pid);
    return pid==spec?"specimen":pid==Process.GetCurrentProcess().Id?"behind":"other"; }
  static void Press(int x,int y){ var u=Under(x,y); POINT p; GetCursorPos(out p);
    if(u=="other"||p.X!=x||p.Y!=y) throw new Exception("not our window or cursor moved: "+u); down=true; Send(x,y,2); }
  static void Up(int x,int y){ Send(x,y,4); down=false; }
  static void Click(string n,int x,int y){ Send(x,y,0); Thread.Sleep(200); Quiet.Log("click "+n+" ("+x+","+y+") under="+Under(x,y)); Press(x,y); Thread.Sleep(60); Up(x,y); Thread.Sleep(250); }
  static void Drop(string n,int x,int y){ int sx=2225,sy=425; Send(sx,sy,0); Thread.Sleep(200); Press(sx,sy); Thread.Sleep(120);
    for(int i=1;i<=15;i++){ Send(sx+(x-sx)*i/15, sy+(y-sy)*i/15,0); Thread.Sleep(20);} Thread.Sleep(300);
    Send(x,y,0); Quiet.Log("drop "+n+" ("+x+","+y+") under="+Under(x,y)); Up(x,y); Thread.Sleep(400); }
  public static void Run(string root){
    SetProcessDpiAwarenessContext((IntPtr)(-4));
    string dir=Path.Combine(root,"target\\pilot-window-overflow\\m"); string file=Path.Combine(dir,"drop.txt"); File.WriteAllText(file,"x");
    var back=new Quiet("behind",new Rectangle(850,150,1180,1340),Color.White); back.AllowDrop=true;
    back.MouseDown+=(s,e)=>Quiet.Log("  behind got click ("+Cursor.Position.X+","+Cursor.Position.Y+")");
    back.DragOver+=(s,e)=>{ e.Effect=DragDropEffects.Copy; };
    back.DragDrop+=(s,e)=>Quiet.Log("  behind got drop ("+e.X+","+e.Y+")");
    var src=new Quiet("source",new Rectangle(2100,300,250,250),Color.SteelBlue);
    src.MouseDown+=(s,e)=>{ var d=new DataObject(); var c=new StringCollection(); c.Add(file); d.SetFileDropList(c); var r=src.DoDragDrop(d,DragDropEffects.Copy); Quiet.Log("  source effect="+r); };
    src.Show(); int rc=0;
    back.Shown+=(s,e)=>{ var t=new Thread(()=>{ POINT home; GetCursorPos(out home); Process p=null;
      try{ var log=Path.Combine(dir,"m7.log");
        p=Process.Start(new ProcessStartInfo(Path.Combine(root,"target\\release\\examples\\pilot-window-overflow.exe"),
          "--log \""+log+"\" --script \"move:1200,500;margin:150,150,150,150;wait:14000;pass:off;wait:3000\""){UseShellExecute=false,CreateNoWindow=true});
        spec=p.Id; Thread.Sleep(2500);
        Click("transparent-corner",950,250); Click("transparent-side",1000,820); Click("body",1400,1000); Click("arm",1120,820);
        Drop("transparent-corner",950,250); Drop("transparent-side",1000,820); Drop("body",1400,1000); Drop("arm",1120,820);
        for(int i=0;i<150;i++){ string s2; using(var f=new StreamReader(new FileStream(log,FileMode.Open,FileAccess.Read,FileShare.ReadWrite))) s2=f.ReadToEnd(); if(s2.Contains("Pass(false)")) break; Thread.Sleep(100);} 
        Thread.Sleep(200); Click("control-pass-off",950,250);
      }catch(Exception x){ Quiet.Log("FAIL "+x.Message); rc=1; }
      finally{ try{ if(down){ POINT q; GetCursorPos(out q); Up(q.X,q.Y);} Send(home.X,home.Y,0);}catch(Exception){} if(p!=null && !p.WaitForExit(8000)) p.Kill(); back.BeginInvoke((Action)(()=>Application.Exit())); } }); t.Start(); };
    Application.Run(back); Quiet.Log("done rc="+rc);
  }
}
"@
if($Check){'compiled';exit 0}
[M7]::Run($Root)
