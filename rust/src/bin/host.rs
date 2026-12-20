// Integrated CI-only host: verified API framing + synthetic capture + child Iced UI.
use clipboard_integrated_lab::{self as storage,Store};
use std::{path::PathBuf,process::{Child,Command,Stdio},os::windows::process::CommandExt,time::{Duration,Instant}};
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
 fn RegisterHotKey(h:Hwnd,id:i32,modifiers:u32,key:u32)->i32;
 fn UnregisterHotKey(h:Hwnd,id:i32)->i32;
 fn AddClipboardFormatListener(h:Hwnd)->i32;
 fn SetTimer(h:Hwnd,id:usize,ms:u32,callback:usize)->usize;
 fn KillTimer(h:Hwnd,id:usize)->i32;
 fn RemoveClipboardFormatListener(h:Hwnd)->i32;
 fn DestroyWindow(h:Hwnd)->i32;
 fn GetMessageW(m:*mut Msg,h:Hwnd,min:u32,max:u32)->i32;
 fn TranslateMessage(m:*const Msg)->i32;
 fn DispatchMessageW(m:*const Msg)->isize;
 fn PostMessageW(h:Hwnd,m:u32,w:usize,l:isize)->i32;
}
#[link(name="kernel32")] extern "system" { fn GetModuleHandleW(s:*const u16)->Hwnd; }
const ID:&str=if storage::CANDIDATE{storage::CANDIDATE_ID}else{"mishakov1c.clipboard.icedlab"};
const VERSION:&str=if storage::CANDIDATE{storage::CANDIDATE_VERSION}else{"0.0.1"};
const REQUEST:u32=0x8001;
const UI_HOTKEY:u32=0x8002;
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
fn clipboard_widgets(en:bool,recording:bool,capture_error:bool)->Value{
 let title=localized(en,"Буфер обмена","Clipboard");
 let state=if capture_error{localized(en,"Ошибка записи","Recording error")}else if recording{localized(en,"Запись","Recording")}else{localized(en,"Пауза","Paused")};
 json!([{"id":"clipboard","title":title,"kind":"indicator","elements":[{"type":"text","label":state},{"type":"action","label":localized(en,"История","History"),"commandId":"open"}]}])
}
struct Session{last_id:i64,greeted:bool,started:bool,en:bool,path:Option<PathBuf>}
impl Session {
 fn accept(&mut self,m:&Map<String,Value>)->Option<(Value,Action)>{
  let id=m.get("id")?.as_i64()?;
  if id<=self.last_id||m.get("apiVersion")?.as_i64()!=Some(1){return None;}
  self.last_id=id;
  let method=field(m,"method")?;
  if !self.greeted {
   if method!="hello"||field(m,"pluginId")?!=ID||field(m,"pluginVersion")?!=VERSION||!Path::new(field(m,"dataDirectory")?).is_absolute(){return None;}
   self.en=field(m,"locale")?.to_ascii_lowercase().starts_with("en");
   let path=PathBuf::from(field(m,"dataDirectory")?).join(if storage::CANDIDATE{"history.sqlite"}else{"lab-history.sqlite"});
   if !storage::data_path(&path){return None;}self.path=Some(path);
   self.greeted=true;
   return Some((json!({"apiVersion":1,"id":id,"ok":true,"pluginId":ID,"pluginVersion":VERSION,"commands":[{"id":"open","label":localized(self.en,"История буфера","Clipboard history")},{"id":"quick","label":localized(self.en,"Быстрый доступ","Quick access")}]}),Action::None));
  }
  if storage::CANDIDATE&&method.starts_with("lab"){return Some((json!({"apiVersion":1,"id":id,"ok":false,"error":"Unsupported command"}),Action::None));}
  let action=match method {
   "ping"=>Action::None,
   "shutdown"=>Action::Shutdown,
   "startBackground" if !self.started=>{self.started=true;Action::None},
   "invoke" if field(m,"commandId")==Some("open")=>Action::History,
   "invoke" if field(m,"commandId")==Some("quick")=>Action::Quick,
   "settings"=>Action::Settings,
   "getWidgets" if self.started=>Action::Widgets,
   "labHotkey"=>Action::Hotkey,
   "labRestore"=>Action::Restore,
   "labVerifyRestore"=>Action::VerifyRestore,
   "labPaste"=>Action::Paste,
   "labRecord"=>Action::Record,
   "labPrivacy"=>Action::Privacy,
   "labStop"=>Action::Stop,
   "labCount"=>Action::Count,
   "labInspect"=>Action::Inspect,
   "labVerify"=>Action::Verify,
   "labVerifyFormats"=>Action::VerifyFormats,
   "labVerifyGeneral"=>Action::VerifyGeneral,
   "labSeed"=>Action::Seed,
   "labStatus"=>Action::Status,
   _=>return Some((json!({"apiVersion":1,"id":id,"ok":false,"error":localized(self.en,"Команда не поддерживается.","Unsupported command.")}),Action::None))
  };
  Some((json!({"apiVersion":1,"id":id,"ok":true}),action))
 }
}
enum Action{None,Shutdown,History,Settings,Quick,Widgets,Hotkey,Restore,VerifyRestore,Paste,Record,Privacy,Stop,Count,Inspect,Verify,VerifyFormats,VerifyGeneral,Seed,Status}
type UiRequest=(u32,u32,Option<Vec<String>>);
struct UiContext<'a>{dispatcher:usize,tx:&'a mpsc::Sender<UiRequest>,hotkey:u32,history_hotkey:u32,settings_enabled:bool,target:Option<storage::restore::PasteTarget>,recording:bool}
fn apply_hotkey(dispatcher:Hwnd,path:&Path,key:u32,hotkey:&mut u32,hotkey_id:&mut i32,other:u32,history:bool)->(bool,i32){unsafe{
 if !matches!(key,0|0x56|0x42|0x4a|0x48)||key!=0&&key==other{return (false,0);}
 let file=if history{"history-hotkey.json"}else{"hotkey.json"};
 if key==*hotkey{return (storage::preferences::save(path,file,&key).is_ok(),0);}
 let base=if history{0x43}else{0x41};let next=if *hotkey_id==base{base+1}else{base};
 if key!=0&&RegisterHotKey(dispatcher,next,0x4006,key)==0{return (false,std::io::Error::last_os_error().raw_os_error().unwrap_or(0));}
 if storage::preferences::save(path,file,&key).is_err(){if key!=0{UnregisterHotKey(dispatcher,next);}return (false,0);}
 if *hotkey!=0{UnregisterHotKey(dispatcher,*hotkey_id);}
 *hotkey=key;*hotkey_id=next;(true,0)
}}
#[derive(Default)]struct UiChild(Option<Child>,Option<std::sync::Arc<std::sync::atomic::AtomicBool>>);
impl UiChild{
 fn cancel_activation(&mut self){
  if let Some(cancel)=self.1.take(){cancel.store(true,std::sync::atomic::Ordering::Release);}
 }
 fn activate_window(&mut self,pid:u32,prefix:&'static str,origin:storage::window_focus::Origin)->Result<u32,String>{
  self.cancel_activation();
  match storage::window_focus::activate(pid,prefix,origin){
   Ok(_result)=>{
    #[cfg(not(feature="candidate"))]storage::lab_startup::mark("active",matches!(_result,storage::window_focus::Activation::Foreground) as usize);
    Ok(pid)
   },
   Err(e) if e==storage::window_focus::READINESS_TIMEOUT=>{
    // Only a live child can have an outstanding startup request. A separate
    // bounded worker allows the protocol and capture loop to keep servicing IPC.
    if self.pid()?!=pid{return Err(format!("UI child exited before readiness: {prefix} (PID {pid})"));}
    let cancel=std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    self.1=Some(cancel.clone());
    #[cfg(not(feature="candidate"))]storage::lab_startup::mark("deferred",0);
    thread::Builder::new().name("clipboard-ui-readiness".into()).spawn(move||{
     match storage::window_focus::activate_deferred(pid,prefix,origin,&cancel){
      Ok(_result)=>{
       #[cfg(not(feature="candidate"))]storage::lab_startup::mark("active",matches!(_result,storage::window_focus::Activation::Foreground) as usize);
      },
      Err(e)=>if !cancel.load(std::sync::atomic::Ordering::Acquire){eprintln!("UI readiness: {prefix} (PID {pid}): {e}");}
     }
    }).map_err(|e|format!("Cannot start UI readiness worker: {e}"))?;
    Ok(pid)
   },
   Err(e)=>Err(format!("{prefix} (PID {pid}): {e}"))
  }
 }
 fn pid(&mut self)->Result<u32,String>{
  if let Some(c)=self.0.as_mut(){if c.try_wait().map_err(|_|"UI status")?.is_none(){return Ok(c.id());}}
  self.cancel_activation();self.0=None;Ok(0)
 }
 fn show(&mut self,path:&Path,en:bool,mode:u8,ctx:UiContext<'_>)->Result<u32,String>{
  let prefix=match mode{1=>localized(en,"ClipboardPlugin — Настройки","ClipboardPlugin — Settings"),2=>localized(en,"Буфер обмена — Быстрый доступ","Clipboard — Quick access"),_=>localized(en,"AppShelf — Буфер обмена","AppShelf — Clipboard")};
  let origin=storage::window_focus::foreground();
  let pid=self.pid()?;if pid!=0{
   return self.activate_window(pid,prefix,origin);
  }
  let exe=std::env::current_exe().map_err(|_|"host exe")?.with_file_name("clipboard_integrated_ui.exe");
  let mut cmd=Command::new(exe);
  cmd.env("APPSHELF_ICED_LAB_DB",path).env("APPSHELF_UI_HOST_PID",std::process::id().to_string()).env_remove("APPSHELF_LAB_PASTE_TARGET").env_remove("APPSHELF_LAB_HOTKEY_UI").env_remove("APPSHELF_HISTORY_HOTKEY")
   .arg(if en{"--en"}else{"--ru"}).arg(match mode{1=>"--settings",2=>"--quick",_=>"--history"})
   .stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::inherit()).creation_flags(0x08000000);
  if mode==2{if let Some(t)=ctx.target{cmd.env("APPSHELF_LAB_PASTE_TARGET",serde_json::to_string(&t).map_err(|_|"Target encoding")?);}}
  if mode==1&&ctx.settings_enabled{cmd.env("APPSHELF_LAB_HOTKEY_UI",ctx.hotkey.to_string()).env("APPSHELF_HISTORY_HOTKEY",ctx.history_hotkey.to_string()).env("APPSHELF_LAB_RECORDING",if ctx.recording{"1"}else{"0"}).stdout(Stdio::piped());}
  if mode==0&&ctx.settings_enabled{cmd.env("APPSHELF_UI_MANAGER","1").env("APPSHELF_LAB_RECORDING",if ctx.recording{"1"}else{"0"}).stdout(Stdio::piped());}
  #[cfg(not(feature="candidate"))]storage::lab_startup::mark("spawn",0);
  let mut child=cmd.spawn().map_err(|_|"UI spawn")?;let pid=child.id();
  #[cfg(not(feature="candidate"))]storage::lab_startup::mark("spawned",0);
  if let Some(mut out)=child.stdout.take(){
   let tx=ctx.tx.clone();let dispatcher=ctx.dispatcher;
   thread::spawn(move||{let mut b=[0;4];while out.read_exact(&mut b).is_ok(){
    let key=u32::from_le_bytes(b);
    let names=if key==0x103{
     if out.read_exact(&mut b).is_err(){break;}let n=u32::from_le_bytes(b) as usize;
     if n==0||n>4096{break;}let mut bytes=vec![0;n];if out.read_exact(&mut bytes).is_err(){break;}
     serde_json::from_slice::<Vec<String>>(&bytes).ok()
    }else{None};
    if tx.send((pid,key,names)).is_err(){break;}
    if unsafe{PostMessageW(dispatcher as Hwnd,UI_HOTKEY,0,0)}==0{break;}
   }});
  }
  self.0=Some(child);
  self.activate_window(pid,prefix,origin)
 }
 fn diagnostics_reply(&mut self,d:&storage::diagnostics::Diagnostics,recording:bool,fault:bool){
  if let Some(input)=self.0.as_mut().and_then(|c|c.stdin.as_mut()){
   if let Ok(bytes)=serde_json::to_vec(&(d,recording,fault)){
    if bytes.len()<=4096{let mut b=[0u8;8];b[..4].copy_from_slice(&6u32.to_le_bytes());b[4..].copy_from_slice(&(bytes.len() as u32).to_le_bytes());let _=input.write_all(&b).and_then(|_|input.write_all(&bytes)).and_then(|_|input.flush());}
   }
  }
 }
 fn reply(&mut self,tag:u32,key:u32){
  if let Some(input)=self.0.as_mut().and_then(|c|c.stdin.as_mut()){
   let mut b=[0u8;8];b[..4].copy_from_slice(&tag.to_le_bytes());b[4..].copy_from_slice(&key.to_le_bytes());let _=input.write_all(&b).and_then(|_|input.flush());
  }
 }
}
impl Drop for UiChild{fn drop(&mut self){
 self.cancel_activation();
 if let Some(mut c)=self.0.take(){drop(c.stdin.take());let until=Instant::now()+Duration::from_millis(600);
  while Instant::now()<until{if matches!(c.try_wait(),Ok(Some(_))){return;}thread::sleep(Duration::from_millis(20));}
  let _=c.kill();let _=c.wait();
 }
}}
fn lab_path(path:&Path)->bool{storage::data_path(path)}
fn stop_recording(dispatcher:Hwnd,recording:&mut bool){unsafe{
 if *recording{RemoveClipboardFormatListener(dispatcher);*recording=false;}
}}
fn start_recording(dispatcher:Hwnd,path:&Path,store:&mut Option<Store>,policy:&mut storage::privacy::Policy,recording:&mut bool,last_sequence:&mut u32,capture_error:&mut bool)->Result<(),String>{unsafe{
 if *recording{return Ok(());}
 *policy=storage::privacy::Policy::load(path)?;
 if store.is_none(){
  std::fs::create_dir_all(path.parent().ok_or("path")?).map_err(|_|"directory")?;
  if !storage::CANDIDATE&&path.exists(){return Err("existing lab database rejected".into());}
  *store=Some(Store::open(path.to_str().ok_or("path")?)?);
 }
 store.as_mut().ok_or("No database")?.maintain()?;
 if SetTimer(dispatcher,0x4141,3_600_000,0)==0{return Err("Maintenance timer failed".into());}
 *last_sequence=storage::clipboard_sequence();
 if AddClipboardFormatListener(dispatcher)==0{return Err("listener".into());}
 *recording=true;*capture_error=false;Ok(())
}}
fn main(){
 if !storage::allowed(){std::process::exit(2);}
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
  let (ui_tx,ui_rx)=mpsc::channel::<UiRequest>();
  let mut session=Session{last_id:0,greeted:false,started:false,en:false,path:None};
  let mut history=UiChild::default();let mut settings=UiChild::default();let mut quick=UiChild::default();let mut output=io::stdout().lock();
  let owner=storage::test_owner();
  let controls=owner.is_some()||(storage::CANDIDATE&&!storage::lab_allowed());
  let general=storage::CANDIDATE||std::env::var("APPSHELF_LAB_GENERAL").as_deref()==Ok("1");
  let mut hotkey=0u32;let mut hotkey_id=0x41i32;let mut history_hotkey=0u32;let mut history_hotkey_id=0x43i32;
  let mut diagnostics=storage::diagnostics::Diagnostics::default();
  let mut policy=storage::privacy::Policy::default();let mut recording=false;let mut capture_error=false;let mut store:Option<Store>=None;let mut last_sequence=storage::clipboard_sequence();
  let mut msg:Msg=std::mem::zeroed();
  loop{
   if GetMessageW(&mut msg,null_mut(),0,0)<=0{break;}
   if msg.message==0x0312&&msg.hwnd==dispatcher{
    let modifiers=(msg.lparam as u32)&0xffff;let key=(msg.lparam as u32)>>16;
    if modifiers==6&&session.started{
     if let Some(path)=session.path.as_ref().filter(|p|lab_path(p)){
      if hotkey!=0&&key==hotkey&&msg.wparam==hotkey_id as usize{
       let target=storage::restore::snapshot_target();if storage::CANDIDATE&&target.is_some(){drop(std::mem::take(&mut quick));}
       let _=quick.show(path,session.en,2,UiContext{dispatcher:handle,tx:&ui_tx,hotkey,history_hotkey,settings_enabled:false,target,recording});
      }else if history_hotkey!=0&&key==history_hotkey&&msg.wparam==history_hotkey_id as usize{
       #[cfg(not(feature="candidate"))]storage::lab_startup::mark("dispatch",0);
       let _=history.show(path,session.en,0,UiContext{dispatcher:handle,tx:&ui_tx,hotkey,history_hotkey,settings_enabled:controls,target:None,recording});
      }
     }
    }
    continue;
   }
   if msg.message==UI_HOTKEY&&msg.hwnd==dispatcher{
    if let Ok((pid,key,names))=ui_rx.try_recv(){
     if controls&&session.started&&history.pid().ok()==Some(pid){
      if let Some(path)=session.path.as_ref().filter(|p|lab_path(p)){
       if key==0x106{
        let ok=settings.show(path,session.en,1,UiContext{dispatcher:handle,tx:&ui_tx,hotkey,history_hotkey,settings_enabled:true,target:None,recording}).is_ok();
        history.reply(8,ok as u32);
       }else if key==0x107{history.reply(7,(recording as u32)|((capture_error as u32)<<1));}
      }
     }else if controls&&session.started&&settings.pid().ok()==Some(pid){
      if let Some(path)=session.path.as_ref().filter(|p|lab_path(p)){
       if key==0x104{settings.diagnostics_reply(&diagnostics,recording,capture_error);}
       else if key==0x105{diagnostics=Default::default();settings.diagnostics_reply(&diagnostics,recording,capture_error);}
       else if key==0x103{
        let ok=names.and_then(|n|storage::privacy::Policy::checked(n).ok()).is_some_and(|next|{
         if next.save(path).is_err(){return false;}policy=next;last_sequence=storage::clipboard_sequence();true
        });
        settings.reply(if ok{5}else{4},0);
       }else if matches!(key,0x100|0x101|0x102){
        let ok=match key{
         0x100=>{let ok=start_recording(dispatcher,path,&mut store,&mut policy,&mut recording,&mut last_sequence,&mut capture_error).is_ok();if !ok{capture_error=true;false}else if storage::CANDIDATE&&storage::preferences::save(path,"recording.json",&false).is_err(){stop_recording(dispatcher,&mut recording);capture_error=true;false}else{true}},
         0x101=>{stop_recording(dispatcher,&mut recording);let ok=!storage::CANDIDATE||storage::preferences::save(path,"recording.json",&true).is_ok();if !ok{capture_error=true;}ok},_=>true
        };
        settings.reply(if ok{3}else{2},(recording as u32)|((capture_error as u32)<<1));
       }else if key&!0xff==0x200{
        let (ok,_)=apply_hotkey(dispatcher,path,key&0xff,&mut history_hotkey,&mut history_hotkey_id,hotkey,true);settings.reply(if ok{9}else{10},history_hotkey);
       }else{let (ok,_)=apply_hotkey(dispatcher,path,key,&mut hotkey,&mut hotkey_id,history_hotkey,false);settings.reply(ok as u32,hotkey);}
      }
     }
    }
    continue;
   }
   if msg.message==0x0113&&msg.hwnd==dispatcher&&msg.wparam==0x4141{
    if let Some(s)=store.as_mut(){if s.maintain().is_err(){stop_recording(dispatcher,&mut recording);capture_error=true;diagnostics.add(storage::diagnostics::Outcome::StorageError);}}
    continue;
   }
   if msg.message==0x031d && msg.hwnd==dispatcher && recording{
    let seq=storage::clipboard_sequence();
    if seq!=last_sequence{
     last_sequence=seq;
     if let Some(s)=&mut store{
      // Retry a fresh, independently privacy-checked snapshot when delayed
      // rendering or another writer changes the sequence. Never reuse parts.
      match storage::diagnostics::retry_capture(&mut diagnostics,|last|{
       let seq=storage::clipboard_sequence();
       let pid=if storage::CANDIDATE{storage::owner_pid()}else{owner.unwrap_or(0)};
       last_sequence=seq;
       storage::capture(dispatcher,pid,seq,s,general,&policy,last)
      },||thread::sleep(Duration::from_millis(50))){
       Ok(outcome)=>diagnostics.add(outcome),
       Err(_)=>{diagnostics.add(storage::diagnostics::Outcome::StorageError);RemoveClipboardFormatListener(dispatcher);recording=false;capture_error=true;}
      }
     }
    }else{diagnostics.add(storage::diagnostics::Outcome::SameSequence);}
    continue;
   }
   if msg.message!=REQUEST||msg.hwnd!=dispatcher{TranslateMessage(&msg);DispatchMessageW(&msg);continue;}
   let Ok(Some(Envelope(m)))=rx.try_recv() else{break;};
   let Some((mut response,action))=session.accept(&m) else{break;};
   let result=(||->Result<(),String>{
    let path=session.path.as_ref().ok_or("no hello")?;
    match action{
     Action::None if response["ok"]==true&&field(&m,"method")==Some("startBackground")&&controls&&lab_path(path)=>{
      if storage::CANDIDATE&&path.exists(){
       match Store::open(path.to_str().ok_or("path")?).and_then(|mut s|{s.maintain()?;Ok(s)}){Ok(s)=>{store=Some(s);let _=SetTimer(dispatcher,0x4141,3_600_000,0);},Err(_)=>capture_error=true}
      }
      if storage::CANDIDATE{match storage::preferences::paused(path){Ok(false)=>{if start_recording(dispatcher,path,&mut store,&mut policy,&mut recording,&mut last_sequence,&mut capture_error).is_err(){capture_error=true;}},Ok(true)=>{},Err(_)=>capture_error=true}}
      let configured=storage::preferences::load::<u32>(path,"hotkey.json").unwrap_or(if storage::CANDIDATE{0x56}else{0});
      if hotkey==0&&matches!(configured,0x56|0x42|0x4a|0x48)&&configured!=history_hotkey&&RegisterHotKey(dispatcher,hotkey_id,0x4006,configured)!=0{hotkey=configured;}
      let configured_history=storage::preferences::load::<u32>(path,"history-hotkey.json").unwrap_or(if storage::CANDIDATE{0x48}else{0});
      if history_hotkey==0&&matches!(configured_history,0x56|0x42|0x4a|0x48)&&configured_history!=hotkey&&RegisterHotKey(dispatcher,history_hotkey_id,0x4006,configured_history)!=0{history_hotkey=configured_history;}
     },
     Action::Widgets=>{response["widgets"]=clipboard_widgets(session.en,recording,capture_error);},
     Action::History|Action::Settings|Action::Quick=>{
      #[cfg(not(feature="candidate"))]storage::lab_startup::mark("dispatch",0);
      if !lab_path(path){return Err("invalid lab path".into());}
      let ctx=UiContext{dispatcher:handle,tx:&ui_tx,hotkey,history_hotkey,settings_enabled:controls&&session.started,target:None,recording};
      let pid=match action{Action::History=>history.show(path,session.en,0,ctx)?,Action::Settings=>settings.show(path,session.en,1,ctx)?,_=>quick.show(path,session.en,2,ctx)?};
      response["uiPid"]=json!(pid);
     },
     Action::Restore|Action::VerifyRestore|Action::Paste=>{
      if owner.is_none()||!session.started||!lab_path(path){return Err("Test restore unavailable".into());}
      let kind=field(&m,"fixture").ok_or("Missing fixture")?;
      let plain=m.get("plain").and_then(Value::as_bool).ok_or("Missing mode")?;
      let parts=store.as_ref().ok_or("no database")?.restore_fixture(kind)?;
      match action{
       Action::Restore=>{storage::restore::restore(&parts,plain,dispatcher as usize)?;},
       Action::VerifyRestore=>{storage::restore::verify(&parts,plain,dispatcher as usize)?;},
       _=>{let target=m.get("target").and_then(Value::as_u64).and_then(|n|usize::try_from(n).ok()).ok_or("Missing test target")?;
        storage::restore::paste_test(&parts,plain,dispatcher as usize,target)?;}
      }
     },
     Action::Hotkey=>{
      if owner.is_none()||!session.started||!lab_path(path){return Err("Test hotkey unavailable".into());}
      let key=m.get("key").and_then(Value::as_u64).filter(|v|matches!(*v,0|0x56|0x42|0x4a|0x48)).ok_or("Invalid hotkey")? as u32;
      let is_history=m.get("history").and_then(Value::as_bool)==Some(true);
       let (accepted,win32_error)=if is_history{apply_hotkey(dispatcher,path,key,&mut history_hotkey,&mut history_hotkey_id,hotkey,true)}else{apply_hotkey(dispatcher,path,key,&mut hotkey,&mut hotkey_id,history_hotkey,false)};
      response["accepted"]=json!(accepted);response["key"]=json!(if is_history{history_hotkey}else{hotkey});response["win32Error"]=json!(win32_error);
     },
     Action::Record=>{
      if !session.started||owner.is_none()||!lab_path(path){return Err("synthetic opt-in unavailable".into());}
      start_recording(dispatcher,path,&mut store,&mut policy,&mut recording,&mut last_sequence,&mut capture_error)?;
     },
     Action::Privacy=>{
      if !session.started||owner.is_none()||!lab_path(path){return Err("Test privacy unavailable".into());}
      let extra=m.get("exclusions").and_then(Value::as_array).ok_or("Missing exclusions")?;
      if extra.len()>24{return Err("Too many exclusions".into());}
      let names=extra.iter().map(|v|v.as_str().map(str::to_string).ok_or("Invalid executable name")).collect::<Result<Vec<_>,_>>()?;
      let next=storage::privacy::Policy::checked(names)?;
      next.save(path)?;policy=next;last_sequence=storage::clipboard_sequence();
     },
     Action::Stop=>{stop_recording(dispatcher,&mut recording);},
     Action::Count=>{response["count"]=json!(store.as_ref().map(|s|s.count()).transpose()?.unwrap_or(0));},
     Action::Inspect=>{
      if owner.is_none()||!session.started||!lab_path(path){return Err("Test inspection unavailable".into());}
      let s=store.as_ref().ok_or("No test database")?;let rows=s.rows("",0)?;
      response["count"]=json!(rows.len());response["pinned"]=json!(rows.iter().filter(|r|r.pinned).count());response["favorite"]=json!(rows.iter().filter(|r|r.favorite).count());
     },
     Action::Verify=>{store.as_ref().ok_or("no database")?.verify_media()?;},
     Action::VerifyFormats=>{store.as_ref().ok_or("no database")?.verify_formats()?;},
     Action::VerifyGeneral=>{if !general{return Err("General lab mode disabled".into());}store.as_ref().ok_or("no database")?.verify_general()?;},
     Action::Seed=>{if recording{return Err("stop before seed".into());}store.as_mut().ok_or("no database")?.seed()?;},
     Action::Status=>{response["historyPid"]=json!(history.pid()?);response["settingsPid"]=json!(settings.pid()?);response["quickPid"]=json!(quick.pid()?);response["hotkey"]=json!(hotkey);response["historyHotkey"]=json!(history_hotkey);response["recording"]=json!(recording);response["captureError"]=json!(capture_error);response["diagnostics"]=json!(diagnostics);},
     _=>{}
    }Ok(())
   })();
   if let Err(e)=result{response["ok"]=json!(false);response["error"]=json!(e);}
   if write_frame(&mut output,&response).is_err()||matches!(action,Action::Shutdown){break;}
  }
  if recording{RemoveClipboardFormatListener(dispatcher);}if hotkey!=0{UnregisterHotKey(dispatcher,hotkey_id);}if history_hotkey!=0{UnregisterHotKey(dispatcher,history_hotkey_id);}KillTimer(dispatcher,0x4141);drop(quick);drop(history);drop(settings);drop(store);DestroyWindow(dispatcher);
 }
}
#[cfg(test)] mod tests{
 use super::*;
 fn frame(s:&str)->Vec<u8>{let mut b=(s.len() as u32).to_le_bytes().to_vec();b.extend(s.as_bytes());b}
 #[test] fn framing(){let b=frame(r#"{"id":1,"apiVersion":1,"method":"ping"}"#);assert!(read_frame(&mut &b[..]).unwrap().is_some());assert!(read_frame(&mut &[][..]).unwrap().is_none());for b in [vec![0;4],65537u32.to_le_bytes().to_vec(),vec![8,0,0,0,b'{'],frame(r#"{"id":1,"id":2}"#),frame("[]"),frame("{\"x\":1} garbage")]{assert!(read_frame(&mut &b[..]).is_err());}}
 #[test] fn compact_indicator_localized_states(){
  for (en,title,on,off,error) in [(true,"Clipboard","Recording","Paused","Recording error"),(false,"Буфер обмена","Запись","Пауза","Ошибка записи")]{
   for (recording,fault,state) in [(true,false,on),(false,false,off),(true,true,error),(false,true,error)]{
    let w=clipboard_widgets(en,recording,fault);
    assert_eq!(w[0]["title"].as_str(),Some(title));
    assert_eq!(w[0]["elements"][0]["label"].as_str(),Some(state));
    assert_eq!(w[0]["elements"][1]["commandId"].as_str(),Some("open"));
    assert_eq!(w[0]["id"].as_str(),Some("clipboard"));
   }
  }
 }
 #[test] fn response(){let mut b=Vec::new();write_frame(&mut b,&json!({"id":1})).unwrap();assert_eq!(u32::from_le_bytes(b[..4].try_into().unwrap()) as usize,b.len()-4);}
}
