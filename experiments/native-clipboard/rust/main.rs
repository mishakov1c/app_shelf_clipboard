// Synthetic Windows-only benchmark. Not an AppShelf plugin; no release package.
use std::{env,ffi::{c_char,c_void,CStr,CString},io::{self,BufRead,Write},mem::zeroed,ptr::{null,null_mut},sync::mpsc,thread};
type Hwnd=*mut c_void; type Db=*mut c_void; type Stmt=*mut c_void;
#[repr(C)] struct Point{x:i32,y:i32}
#[repr(C)] struct Msg{hwnd:Hwnd,message:u32,wparam:usize,lparam:isize,time:u32,pt:Point,private:u32}
#[repr(C)] struct WndClass{style:u32,proc:extern "system" fn(Hwnd,u32,usize,isize)->isize,cls:i32,wnd:i32,instance:Hwnd,icon:Hwnd,cursor:Hwnd,background:Hwnd,menu:*const u16,name:*const u16}
#[link(name="user32")] extern "system" {
 fn RegisterClassW(c:*const WndClass)->u16;
 fn CreateWindowExW(ex:u32,class:*const u16,title:*const u16,style:u32,x:i32,y:i32,w:i32,h:i32,parent:Hwnd,menu:Hwnd,instance:Hwnd,param:*mut c_void)->Hwnd;
 fn DefWindowProcW(h:Hwnd,m:u32,w:usize,l:isize)->isize;
 fn ShowWindow(h:Hwnd,n:i32)->i32; fn SetWindowTextW(h:Hwnd,s:*const u16)->i32;
 fn DestroyWindow(h:Hwnd)->i32; fn GetMessageW(m:*mut Msg,h:Hwnd,min:u32,max:u32)->i32;
 fn TranslateMessage(m:*const Msg)->i32; fn DispatchMessageW(m:*const Msg)->isize;
 fn PostMessageW(h:Hwnd,m:u32,w:usize,l:isize)->i32;
 fn AddClipboardFormatListener(h:Hwnd)->i32; fn RemoveClipboardFormatListener(h:Hwnd)->i32;
 fn GetClipboardOwner()->Hwnd; fn GetWindowThreadProcessId(h:Hwnd,p:*mut u32)->u32;
 fn OpenClipboard(h:Hwnd)->i32; fn CloseClipboard()->i32; fn GetClipboardData(f:u32)->Hwnd;
}
#[link(name="kernel32")] extern "system" {
 fn GetModuleHandleW(s:*const u16)->Hwnd;
 fn GlobalLock(h:Hwnd)->*const u16; fn GlobalUnlock(h:Hwnd)->i32; fn GlobalSize(h:Hwnd)->usize;
}
#[link(name="winsqlite3")] extern "C" {
 fn sqlite3_open(filename:*const c_char,db:*mut Db)->i32; fn sqlite3_close(db:Db)->i32;
 fn sqlite3_exec(db:Db,sql:*const c_char,callback:*const c_void,arg:*mut c_void,error:*mut *mut c_char)->i32;
 fn sqlite3_prepare_v2(db:Db,sql:*const c_char,len:i32,stmt:*mut Stmt,tail:*mut *const c_char)->i32;
 fn sqlite3_step(s:Stmt)->i32; fn sqlite3_finalize(s:Stmt)->i32;
 fn sqlite3_column_int(s:Stmt,i:i32)->i32; fn sqlite3_column_text(s:Stmt,i:i32)->*const c_char;
}
const COMMAND:u32=0x8001; const CLIPBOARD:u32=0x031d;
fn wide(s:&str)->Vec<u16>{s.encode_utf16().chain(Some(0)).collect()}
fn emit(s:&str){println!("{s}");let _=io::stdout().flush();}
extern "system" fn proc(h:Hwnd,m:u32,w:usize,l:isize)->isize{unsafe{
 if m==0x10 {ShowWindow(h,0);return 0;} DefWindowProcW(h,m,w,l)
}}
struct Store(Db);
impl Store{
 fn open(path:&str)->Result<Self,String>{unsafe{
  let mut db=null_mut();let p=CString::new(path).map_err(|_|"path")?;
  if sqlite3_open(p.as_ptr(),&mut db)!=0{if !db.is_null(){sqlite3_close(db);}return Err("open".into());}
  let s=Self(db);s.exec("PRAGMA journal_mode=DELETE; PRAGMA secure_delete=ON; CREATE TABLE IF NOT EXISTS history(id INTEGER PRIMARY KEY, content TEXT NOT NULL UNIQUE);")?;Ok(s)
 }}
 fn exec(&self,sql:&str)->Result<(),String>{unsafe{
  let s=CString::new(sql).map_err(|_|"sql")?;
  if sqlite3_exec(self.0,s.as_ptr(),null(),null_mut(),null_mut())==0{Ok(())}else{Err("exec".into())}
 }}
 fn query(&self,sql:&str)->Result<(i32,String),String>{unsafe{
  let sql=CString::new(sql).map_err(|_|"sql")?;let mut st=null_mut();
  if sqlite3_prepare_v2(self.0,sql.as_ptr(),-1,&mut st,null_mut())!=0{return Err("prepare".into());}
  let mut count=0;let mut text=String::new();let mut rc=sqlite3_step(st);
  while rc==100{
   count+=1;if count<=20{let p=sqlite3_column_text(st,0);if !p.is_null(){text.push_str(&CStr::from_ptr(p).to_string_lossy());text.push_str("\r\n");}}
   rc=sqlite3_step(st);
  }
  sqlite3_finalize(st);if rc!=101{return Err("step".into());}Ok((count,text))
 }}
 fn count(&self)->Result<i32,String>{unsafe{
  let sql=CString::new("SELECT COUNT(*) FROM history").unwrap();let mut st=null_mut();
  if sqlite3_prepare_v2(self.0,sql.as_ptr(),-1,&mut st,null_mut())!=0{return Err("count".into());}
  let rc=sqlite3_step(st);let n=if rc==100{sqlite3_column_int(st,0)}else{-1};sqlite3_finalize(st);
  if n<0{Err("count".into())}else{Ok(n)}
 }}
 fn add(&self,value:&str)->Result<(),String>{self.exec(&format!("INSERT OR IGNORE INTO history(content) VALUES('{}')",value.replace('\'',"''")))}
 fn seed(&self)->Result<(),String>{
  self.exec("BEGIN; DELETE FROM history;")?;
  for i in 0..5000{let s=format!("synthetic-{i:04} {}{}", "a".repeat(1800),if i==2345{" unique-marker"}else{""});if self.add(&s).is_err(){let _=self.exec("ROLLBACK");return Err("seed".into());}}
  self.exec("COMMIT")
 }
}
impl Drop for Store{fn drop(&mut self){unsafe{sqlite3_close(self.0);}}}
fn capture(h:Hwnd,owner:u32,s:&Store){unsafe{
 let mut pid=0;GetWindowThreadProcessId(GetClipboardOwner(),&mut pid);
 if pid!=owner || OpenClipboard(h)==0{return;}
 pid=0;GetWindowThreadProcessId(GetClipboardOwner(),&mut pid);if pid!=owner{CloseClipboard();return;}
 let mem=GetClipboardData(13);
 if !mem.is_null(){let n=GlobalSize(mem)/2;if n>0&&n<=8192{
  let p=GlobalLock(mem);if !p.is_null(){
   let units=std::slice::from_raw_parts(p,n);let len=units.iter().position(|x|*x==0);
   if let Some(len)=len {if let Ok(value)=String::from_utf16(&units[..len]){
     if value.starts_with("APPSHELF-LAB-")&&value.len()<=4096&&value.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'-'||b==b' '){let _=s.add(&value);}
   }}
   GlobalUnlock(mem);
  }
 }}
 CloseClipboard();
}}
fn main(){
 if env::var("GITHUB_ACTIONS").as_deref()!=Ok("true")||env::var("RUNNER_ENVIRONMENT").as_deref()!=Ok("github-hosted")||env::var("RUNNER_OS").as_deref()!=Ok("Windows"){std::process::exit(2);}
 let owner:u32=env::var("APPSHELF_LAB_OWNER").expect("owner").parse().expect("pid");
 let path=env::var("APPSHELF_LAB_DB").expect("db");
 unsafe{
  let instance=GetModuleHandleW(null());let class=wide("AppShelfNativeLab");
  let c=WndClass{style:0,proc,cls:0,wnd:0,instance,icon:null_mut(),cursor:null_mut(),background:6usize as Hwnd,menu:null(),name:class.as_ptr()};
  assert!(RegisterClassW(&c)!=0);
  let h=CreateWindowExW(0,class.as_ptr(),wide("Clipboard native lab").as_ptr(),0x00cf0000,100,100,620,440,null_mut(),null_mut(),instance,null_mut());
  assert!(!h.is_null());
  let edit=CreateWindowExW(0x200,wide("EDIT").as_ptr(),wide("").as_ptr(),0x50300844,10,10,570,355,h,null_mut(),instance,null_mut());
  assert!(!edit.is_null());
  let (tx,rx)=mpsc::channel::<String>();let handle=h as usize;
  thread::spawn(move||{for line in io::stdin().lock().lines(){let Ok(line)=line else{break};if tx.send(line).is_err(){return;}if PostMessageW(handle as Hwnd,COMMAND,0,0)==0{return;}}let _=tx.send("quit".into());PostMessageW(handle as Hwnd,COMMAND,0,0);});
  let mut store:Option<Store>=None;let mut recording=false;
  emit("OK ready");let mut msg:Msg=zeroed();
  loop{
   let rc=GetMessageW(&mut msg,null_mut(),0,0);if rc<=0{break;}
   if msg.message==CLIPBOARD && recording {if let Some(s)=&store{capture(h,owner,s);}}
   if msg.message==COMMAND{
    let Ok(command)=rx.try_recv() else{continue;};
    if command=="quit"{emit("OK quit");break;}
    let result=(||->Result<String,String>{
     match command.as_str(){
      "ping"=>Ok("pong".into()),
      "record"=>{if store.is_none(){store=Some(Store::open(&path)?);}if !recording{if AddClipboardFormatListener(h)==0{return Err("listener".into());}recording=true;}Ok("recording".into())},
      "stop"=>{if recording{RemoveClipboardFormatListener(h);recording=false;}Ok("off".into())},
      "count"=>Ok(if let Some(s)=&store{s.count()?}else{0}.to_string()),
      "seed"=>{if recording{return Err("stop first".into());}if store.is_none(){store=Some(Store::open(&path)?);}store.as_ref().unwrap().seed()?;Ok("5000".into())},
      "open"=>{if let Some(s)=&store{let (_,rows)=s.query("SELECT content FROM history ORDER BY id DESC LIMIT 20")?;SetWindowTextW(edit,wide(&rows).as_ptr());}ShowWindow(h,5);Ok("open".into())},
      "close"=>{ShowWindow(h,0);Ok("closed".into())},
      _ if command.starts_with("search ")=>{let q=&command[7..];if !q.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'-'||b==b' '){return Err("query".into());}let s=store.as_ref().ok_or("no db")?;let (n,rows)=s.query(&format!("SELECT content FROM history WHERE instr(content,'{q}')>0 ORDER BY id DESC"))?;SetWindowTextW(edit,wide(&rows).as_ptr());Ok(n.to_string())},
      _=>Err(format!("command len={} utf8={}",command.len(),command.as_bytes().iter().take(32).map(|b|format!("{b:02X}")).collect::<Vec<_>>().join("")))
     }
    })();
    match result{Ok(s)=>emit(&format!("OK {s}")),Err(e)=>emit(&format!("ERR {e}"))}
   }else{TranslateMessage(&msg);DispatchMessageW(&msg);}
  }
  if recording{RemoveClipboardFormatListener(h);}DestroyWindow(h);
 }
}
