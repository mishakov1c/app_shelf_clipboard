// Experimental AppShelf API v1 lifecycle probe. No clipboard access or storage.
use serde::{de::{self, MapAccess, Visitor}, Deserialize, Deserializer};
use serde_json::{json, Map, Value};
use std::{ffi::c_void, fmt, io::{self, Read, Write}, path::Path, ptr::{null, null_mut}, sync::mpsc, thread};
type Hwnd = *mut c_void;
#[repr(C)] struct Point { x:i32, y:i32 }
#[repr(C)] struct Msg { hwnd:Hwnd, message:u32, wparam:usize, lparam:isize, time:u32, pt:Point, private:u32 }
#[repr(C)] struct WndClass { style:u32, proc:extern "system" fn(Hwnd,u32,usize,isize)->isize, cls:i32,wnd:i32,instance:Hwnd,icon:Hwnd,cursor:Hwnd,background:Hwnd,menu:*const u16,name:*const u16 }
#[link(name="user32")] extern "system" {
 fn RegisterClassW(c:*const WndClass)->u16;
 fn CreateWindowExW(ex:u32,class:*const u16,title:*const u16,style:u32,x:i32,y:i32,w:i32,h:i32,parent:Hwnd,menu:Hwnd,instance:Hwnd,param:*mut c_void)->Hwnd;
 fn DefWindowProcW(h:Hwnd,m:u32,w:usize,l:isize)->isize;
 fn ShowWindow(h:Hwnd,n:i32)->i32;
 fn SetForegroundWindow(h:Hwnd)->i32;
 fn DestroyWindow(h:Hwnd)->i32;
 fn GetMessageW(m:*mut Msg,h:Hwnd,min:u32,max:u32)->i32;
 fn TranslateMessage(m:*const Msg)->i32;
 fn DispatchMessageW(m:*const Msg)->isize;
 fn PostMessageW(h:Hwnd,m:u32,w:usize,l:isize)->i32;
}
#[link(name="kernel32")] extern "system" { fn GetModuleHandleW(s:*const u16)->Hwnd; }
const ID:&str="mishakov1c.clipboard.rustlab";
const VERSION:&str="0.0.1";
const REQUEST:u32=0x8001;
const MAX_FRAME:usize=65536;
fn wide(s:&str)->Vec<u16>{s.encode_utf16().chain(Some(0)).collect()}
extern "system" fn wndproc(h:Hwnd,m:u32,w:usize,l:isize)->isize { unsafe {
 if m==0x10 || (m==0x111 && (w&0xffff)==101) { ShowWindow(h,0); return 0; }
 DefWindowProcW(h,m,w,l)
}}
struct Envelope(Map<String,Value>);
impl<'de> Deserialize<'de> for Envelope {
 fn deserialize<D:Deserializer<'de>>(d:D)->Result<Self,D::Error>{
  struct V;
  impl<'de> Visitor<'de> for V {
   type Value=Envelope;
   fn expecting(&self,f:&mut fmt::Formatter)->fmt::Result{f.write_str("unique-key JSON object")}
   fn visit_map<A:MapAccess<'de>>(self,mut m:A)->Result<Envelope,A::Error>{
    let mut values=Map::new();
    while let Some((k,v))=m.next_entry::<String,Value>()?{
     if values.insert(k,v).is_some(){return Err(de::Error::custom("duplicate field"));}
    }
    Ok(Envelope(values))
   }
  }
  d.deserialize_map(V)
 }
}
fn depth(v:&Value,n:usize)->bool {
 if n>24{return false;}
 match v {Value::Object(m)=>m.values().all(|v|depth(v,n+1)),Value::Array(a)=>a.iter().all(|v|depth(v,n+1)),_=>true}
}
fn read_frame(r:&mut impl Read)->io::Result<Option<Envelope>>{
 let mut h=[0u8;4];if r.read(&mut h[..1])?==0{return Ok(None);}
 r.read_exact(&mut h[1..])?;
 let n=u32::from_le_bytes(h) as usize;
 if n==0||n>MAX_FRAME{return Err(io::ErrorKind::InvalidData.into());}
 let mut b=vec![0;n];r.read_exact(&mut b)?;
 let e:Envelope=serde_json::from_slice(&b).map_err(|_|io::ErrorKind::InvalidData)?;
 if !e.0.values().all(|v|depth(v,1)){return Err(io::ErrorKind::InvalidData.into());}
 Ok(Some(e))
}
fn write_frame(w:&mut impl Write,v:&Value)->io::Result<()>{
 let b=serde_json::to_vec(v).map_err(|_|io::ErrorKind::InvalidData)?;
 if b.is_empty()||b.len()>MAX_FRAME{return Err(io::ErrorKind::InvalidData.into());}
 w.write_all(&(b.len() as u32).to_le_bytes())?;w.write_all(&b)?;w.flush()
}
fn field<'a>(m:&'a Map<String,Value>,k:&str)->Option<&'a str>{m.get(k)?.as_str()}
fn localized(en:bool,ru:&'static str,english:&'static str)->&'static str{if en{english}else{ru}}
struct Session{last_id:i64,greeted:bool,started:bool,en:bool}
impl Session {
 fn accept(&mut self,m:&Map<String,Value>)->Option<(Value,Action)>{
  let id=m.get("id")?.as_i64()?;
  if id<=self.last_id||m.get("apiVersion")?.as_i64()!=Some(1){return None;}
  self.last_id=id;
  let method=field(m,"method")?;
  if !self.greeted {
   if method!="hello"||field(m,"pluginId")?!=ID||field(m,"pluginVersion")?!=VERSION||!Path::new(field(m,"dataDirectory")?).is_absolute(){return None;}
   self.en=field(m,"locale")?.to_ascii_lowercase().starts_with("en");
   self.greeted=true;
   return Some((json!({"apiVersion":1,"id":id,"ok":true,"pluginId":ID,"pluginVersion":VERSION,"commands":[{"id":"open","label":localized(self.en,"История буфера","Clipboard history")}]}),Action::None));
  }
  let action=match method {
   "ping"=>Action::None,
   "shutdown"=>Action::Shutdown,
   "startBackground" if !self.started=>{self.started=true;Action::None},
   "invoke" if field(m,"commandId")==Some("open")=>Action::History,
   "settings"=>Action::Settings,
   _=>return Some((json!({"apiVersion":1,"id":id,"ok":false,"error":localized(self.en,"Команда не поддерживается.","Unsupported command.")}),Action::None))
  };
  Some((json!({"apiVersion":1,"id":id,"ok":true}),action))
 }
}
enum Action{None,Shutdown,History,Settings}
unsafe fn show(existing:&mut Hwnd,instance:Hwnd,class:&[u16],title:&str,en:bool)->bool{
 if existing.is_null(){
  let h=CreateWindowExW(0,class.as_ptr(),wide(title).as_ptr(),0x00cf0000,120,120,540,250,null_mut(),null_mut(),instance,null_mut());
  if h.is_null(){return false;}
  let label=CreateWindowExW(0,wide("STATIC").as_ptr(),wide(localized(en,"Эксперимент. Запись отключена.","Experiment. Recording disabled.")).as_ptr(),0x50000000,20,20,480,35,h,null_mut(),instance,null_mut());
  let button=CreateWindowExW(0,wide("BUTTON").as_ptr(),wide(localized(en,"Закрыть","Close")).as_ptr(),0x50010000,20,80,110,32,h,101usize as Hwnd,instance,null_mut());
  if label.is_null()||button.is_null(){DestroyWindow(h);return false;}
  *existing=h;
 }
 ShowWindow(*existing,9);SetForegroundWindow(*existing);true
}
fn main(){
 if std::env::var("GITHUB_ACTIONS").as_deref()!=Ok("true")||std::env::var("RUNNER_ENVIRONMENT").as_deref()!=Ok("github-hosted")||std::env::var("RUNNER_OS").as_deref()!=Ok("Windows"){std::process::exit(2);}
 unsafe{
  let instance=GetModuleHandleW(null());let class=wide("AppShelfRustHostLab");
  let wc=WndClass{style:0,proc:wndproc,cls:0,wnd:0,instance,icon:null_mut(),cursor:null_mut(),background:6usize as Hwnd,menu:null(),name:class.as_ptr()};
  if RegisterClassW(&wc)==0{std::process::exit(3);}
  let dispatcher=CreateWindowExW(0,class.as_ptr(),wide("").as_ptr(),0,0,0,0,0,(-3isize) as Hwnd,null_mut(),instance,null_mut());
  if dispatcher.is_null(){std::process::exit(3);}
  let (tx,rx)=mpsc::channel::<Option<Envelope>>();let handle=dispatcher as usize;
  thread::spawn(move||{
   let mut input=io::stdin().lock();
   loop{let request=read_frame(&mut input).ok().flatten();let end=request.is_none();
    if tx.send(request).is_err(){break;}
    if PostMessageW(handle as Hwnd,REQUEST,0,0)==0||end{break;}
   }
  });
  let mut session=Session{last_id:0,greeted:false,started:false,en:false};
  let mut history=null_mut();let mut settings=null_mut();let mut output=io::stdout().lock();
  let mut msg:Msg=std::mem::zeroed();
  loop{
   if GetMessageW(&mut msg,null_mut(),0,0)<=0{break;}
   if msg.message!=REQUEST||msg.hwnd!=dispatcher{TranslateMessage(&msg);DispatchMessageW(&msg);continue;}
   let Ok(Some(Envelope(m)))=rx.try_recv() else{break;};
   let Some((mut response,action))=session.accept(&m) else{break;};
   let success=match action{
    Action::History=>show(&mut history,instance,&class,localized(session.en,"AppShelf — Буфер обмена","AppShelf — Clipboard"),session.en),
    Action::Settings=>show(&mut settings,instance,&class,localized(session.en,"ClipboardPlugin — Настройки","ClipboardPlugin — Settings"),session.en),
    _=>true
   };
   if !success{response["ok"]=json!(false);response["error"]=json!("Window creation failed");}
   if write_frame(&mut output,&response).is_err()||matches!(action,Action::Shutdown){break;}
  }
  if !history.is_null(){DestroyWindow(history);}if !settings.is_null(){DestroyWindow(settings);}DestroyWindow(dispatcher);
 }
}
#[cfg(test)] mod tests{
 use super::*;
 fn frame(s:&str)->Vec<u8>{let mut b=(s.len() as u32).to_le_bytes().to_vec();b.extend(s.as_bytes());b}
 #[test] fn framing(){let b=frame(r#"{"id":1,"apiVersion":1,"method":"ping"}"#);assert!(read_frame(&mut &b[..]).unwrap().is_some());assert!(read_frame(&mut &[][..]).unwrap().is_none());for b in [vec![0;4],65537u32.to_le_bytes().to_vec(),vec![8,0,0,0,b'{'],frame(r#"{"id":1,"id":2}"#),frame("[]"),frame("{\"x\":1} garbage")]{assert!(read_frame(&mut &b[..]).is_err());}}
 #[test] fn response(){let mut b=Vec::new();write_frame(&mut b,&json!({"id":1})).unwrap();assert_eq!(u32::from_le_bytes(b[..4].try_into().unwrap()) as usize,b.len()-4);}
}
