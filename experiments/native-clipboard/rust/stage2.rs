// Stage 2: synthetic mixed-media benchmark only; not an AppShelf plugin.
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
 fn SendMessageW(h:Hwnd,m:u32,w:usize,l:isize)->isize;
 fn IsWindowVisible(h:Hwnd)->i32;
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
#[link(name="gdi32")] extern "system" {
 fn CreateDIBSection(dc:Hwnd,info:*const c_void,usage:u32,bits:*mut *mut c_void,section:Hwnd,offset:u32)->Hwnd;
 fn DeleteObject(obj:Hwnd)->i32;
}
const COMMAND:u32=0x8001; const SELECT:u32=0x8002; const CLIPBOARD:u32=0x031d;
const WIDTH:usize=320; const HEIGHT:usize=240; const TW:usize=128; const TH:usize=96;
fn hex(bytes:&[u8])->String{let mut s=String::with_capacity(bytes.len()*2);for b in bytes{use std::fmt::Write;let _=write!(&mut s,"{b:02X}");}s}
fn unhex(s:&str)->Result<Vec<u8>,String>{if s.len()%2!=0{return Err("hex length".into());}s.as_bytes().chunks_exact(2).map(|v|{let a=(v[0] as char).to_digit(16).ok_or("hex")?;let b=(v[1] as char).to_digit(16).ok_or("hex")?;Ok((a*16+b) as u8)}).collect()}
fn image(seed:u8)->Vec<u8>{
 let mut v=vec![0u8;40+WIDTH*HEIGHT*3];v[0..4].copy_from_slice(&40u32.to_le_bytes());v[4..8].copy_from_slice(&(WIDTH as i32).to_le_bytes());v[8..12].copy_from_slice(&(HEIGHT as i32).to_le_bytes());v[12..14].copy_from_slice(&1u16.to_le_bytes());v[14..16].copy_from_slice(&24u16.to_le_bytes());v[20..24].copy_from_slice(&((WIDTH*HEIGHT*3) as u32).to_le_bytes());
 for y in 0..HEIGHT{for x in 0..WIDTH{let p=40+(y*WIDTH+x)*3;v[p]=(x%256) as u8;v[p+1]=(y%256) as u8;v[p+2]=seed;}}
 v
}
fn file_names(seed:u8)->String{format!("C:\\AppShelf-Lab\\fixture-{seed}-a.txt;C:\\AppShelf-Lab\\fixture-{seed}-b.txt")}
fn file_drop(seed:u8)->Vec<u8>{let mut v=vec![0u8;20];v[0..4].copy_from_slice(&20u32.to_le_bytes());v[16..20].copy_from_slice(&1u32.to_le_bytes());for name in file_names(seed).split(';'){for c in name.encode_utf16().chain(Some(0)){v.extend_from_slice(&c.to_le_bytes());}}v.extend_from_slice(&0u16.to_le_bytes());v}

fn wide(s:&str)->Vec<u16>{s.encode_utf16().chain(Some(0)).collect()}
fn emit(s:&str){println!("{s}");let _=io::stdout().flush();}
extern "system" fn proc(h:Hwnd,m:u32,w:usize,l:isize)->isize{unsafe{
 if m==0x10 {ShowWindow(h,0);return 0;}
 if m==0x111 && (w & 0xffff)==101 && ((w>>16)&0xffff)==1 {PostMessageW(h,SELECT,0,0);return 0;}
 DefWindowProcW(h,m,w,l)
}}
struct Store(Db);
impl Store{
 fn open(path:&str)->Result<Self,String>{unsafe{
  let mut db=null_mut();let p=CString::new(path).map_err(|_|"path")?;
  if sqlite3_open(p.as_ptr(),&mut db)!=0{if !db.is_null(){sqlite3_close(db);}return Err("open".into());}
  let s=Self(db);s.exec("PRAGMA journal_mode=DELETE; PRAGMA secure_delete=ON; CREATE TABLE IF NOT EXISTS history(id INTEGER PRIMARY KEY, content TEXT NOT NULL UNIQUE, kind TEXT NOT NULL DEFAULT 'text', payload BLOB);")?;Ok(s)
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
   count+=1;if count<=100{let p=sqlite3_column_text(st,0);if !p.is_null(){text.push_str(&CStr::from_ptr(p).to_string_lossy());text.push_str("\r\n");}}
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
 fn media(&self,kind:&str,label:&str,payload:&[u8])->Result<(),String>{self.exec(&format!("INSERT OR IGNORE INTO history(content,kind,payload) VALUES('{}','{}',X'{}')",label.replace('\'',"''"),kind,hex(payload)))}
 fn scalar(&self,sql:&str)->Result<String,String>{let (n,t)=self.query(sql)?;if n!=1{return Err("expected one row".into());}Ok(t.trim_end_matches(&['\r','\n'][..]).to_string())}
 fn verify_media(&self)->Result<(),String>{
  for seed in [1u8,2]{for (kind,label,data) in [("image",format!("image-{seed}"),image(seed)),("files",file_names(seed),file_drop(seed))]{
   let sql=format!("SELECT hex(payload) FROM history WHERE kind='{kind}' AND content='{}'",label.replace('\'',"''"));
   if self.scalar(&sql)?!=hex(&data){return Err("payload mismatch".into());}
  }}Ok(())
 }
 fn seed(&self)->Result<(),String>{
  self.exec("BEGIN; DELETE FROM history WHERE kind='text';")?;
  for i in 0..4996{let s=format!("synthetic-{i:04} {}{}", "a".repeat(1800),if i==2345{" unique-marker"}else{""});if self.add(&s).is_err(){let _=self.exec("ROLLBACK");return Err("seed".into());}}
  self.exec("COMMIT")
 }
}
impl Drop for Store{fn drop(&mut self){unsafe{sqlite3_close(self.0);}}}
fn capture(h:Hwnd,owner:u32,s:&Store){unsafe{
 let mut pid=0;GetWindowThreadProcessId(GetClipboardOwner(),&mut pid);
 if pid!=owner || OpenClipboard(h)==0{return;}
 pid=0;GetWindowThreadProcessId(GetClipboardOwner(),&mut pid);if pid!=owner{CloseClipboard();return;}
 // Only exact generated fixtures from the verified writer PID are retained.
 for (format,kind) in [(8u32,"image"),(15u32,"files")] {
  let mem=GetClipboardData(format);if mem.is_null(){continue;}
  let size=GlobalSize(mem);if size==0||size>1024*1024{continue;}
  let ptr=GlobalLock(mem);if ptr.is_null(){continue;}
  let bytes=std::slice::from_raw_parts(ptr as *const u8,size);
  for seed in [1u8,2]{let expected=if format==8{image(seed)}else{file_drop(seed)};
   if bytes.starts_with(&expected){let label=if format==8{format!("image-{seed}")}else{file_names(seed)};let _=s.media(kind,&label,&expected);break;}
  }
  GlobalUnlock(mem);
 }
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
struct Ui{list:Hwnd,detail:Hwnd,preview:Hwnd,bitmap:Hwnd,ids:Vec<i64>}
impl Ui{
 fn clear_preview(&mut self){unsafe{let old=SendMessageW(self.preview,0x172,0,0) as Hwnd;if !old.is_null()&&old!=self.bitmap{DeleteObject(old);}if !self.bitmap.is_null(){DeleteObject(self.bitmap);self.bitmap=null_mut();}}}
 fn page(&mut self,s:&Store,page:usize)->Result<usize,String>{
  if page>10000{return Err("page".into());}
  let (_,rows)=s.query(&format!("SELECT printf('%d|%s|%s',id,kind,substr(content,1,90)) FROM history ORDER BY id DESC LIMIT 100 OFFSET {}",page*100))?;
  self.ids.clear();self.clear_preview();unsafe{SendMessageW(self.list,0x184,0,0);SetWindowTextW(self.detail,wide("").as_ptr());}
  for row in rows.lines(){let mut parts=row.splitn(3,'|');let id=parts.next().ok_or("id")?.parse::<i64>().map_err(|_|"id")?;let kind=parts.next().ok_or("kind")?;let label=parts.next().ok_or("label")?;let caption=wide(&format!("[{kind}] {label}"));unsafe{if SendMessageW(self.list,0x180,0,caption.as_ptr() as isize)<0{return Err("list".into());}}self.ids.push(id);}
  if unsafe{SendMessageW(self.list,0x18b,0,0)}!=self.ids.len() as isize{return Err("list count".into());}Ok(self.ids.len())
 }
 fn select(&mut self,s:&Store,index:usize)->Result<String,String>{
  let id=*self.ids.get(index).ok_or("selection")?;let kind=s.scalar(&format!("SELECT kind FROM history WHERE id={id}"))?;
  let label=s.scalar(&format!("SELECT content FROM history WHERE id={id}"))?;
  self.clear_preview();unsafe{SendMessageW(self.list,0x186,index,0);SetWindowTextW(self.detail,wide(&label).as_ptr());}
  if kind=="image"{
   let dib=unhex(&s.scalar(&format!("SELECT hex(payload) FROM history WHERE id={id}"))?)?;
   if dib!=image(1)&&dib!=image(2){return Err("invalid fixture".into());}
   let mut header=[0u32;10];header[0]=40;header[1]=TW as u32;header[2]=(-(TH as i32)) as u32;header[3]=1|(32<<16);
   unsafe{
    let mut ptr=null_mut();let bmp=CreateDIBSection(null_mut(),header.as_ptr() as *const c_void,0,&mut ptr,null_mut(),0);
    if bmp.is_null()||ptr.is_null(){if !bmp.is_null(){DeleteObject(bmp);}return Err("thumbnail".into());}
    let pixels=std::slice::from_raw_parts_mut(ptr as *mut u8,TW*TH*4);
    for y in 0..TH{for x in 0..TW{let src=40+((HEIGHT-1-y*HEIGHT/TH)*WIDTH+x*WIDTH/TW)*3;let dst=(y*TW+x)*4;pixels[dst..dst+3].copy_from_slice(&dib[src..src+3]);pixels[dst+3]=0;}}
    self.bitmap=bmp;SendMessageW(self.preview,0x172,0,bmp as isize);
    if SendMessageW(self.preview,0x173,0,0)==0{return Err("thumbnail attach".into());}
   }
  }
  Ok(kind)
 }
}
impl Drop for Ui{fn drop(&mut self){self.clear_preview();}}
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
  let edit=CreateWindowExW(0x200,wide("EDIT").as_ptr(),wide("").as_ptr(),0x50300844,295,120,285,245,h,null_mut(),instance,null_mut());
  let list=CreateWindowExW(0x200,wide("LISTBOX").as_ptr(),wide("").as_ptr(),0x50a10101,10,10,275,355,h,101usize as Hwnd,instance,null_mut());
  let preview=CreateWindowExW(0,wide("STATIC").as_ptr(),wide("").as_ptr(),0x5000000e,295,10,TW as i32,TH as i32,h,null_mut(),instance,null_mut());
  assert!(!edit.is_null()&&!list.is_null()&&!preview.is_null());
  let mut ui=Ui{list,detail:edit,preview,bitmap:null_mut(),ids:Vec::new()};
  let (tx,rx)=mpsc::channel::<String>();let handle=h as usize;
  thread::spawn(move||{for line in io::stdin().lock().lines(){let Ok(line)=line else{break};if tx.send(line).is_err(){return;}if PostMessageW(handle as Hwnd,COMMAND,0,0)==0{return;}}let _=tx.send("quit".into());PostMessageW(handle as Hwnd,COMMAND,0,0);});
  let mut store:Option<Store>=None;let mut recording=false;
  emit("OK ready");let mut msg:Msg=zeroed();
  loop{
   let rc=GetMessageW(&mut msg,null_mut(),0,0);if rc<=0{break;}
   if msg.message==CLIPBOARD && recording {if let Some(s)=&store{capture(h,owner,s);}}
   if msg.message==SELECT{let index=SendMessageW(list,0x188,0,0);if index>=0{if let Some(s)=&store{let _=ui.select(s,index as usize);}}continue;}
   if msg.message==COMMAND{
    let Ok(command)=rx.try_recv() else{continue;};
    if command=="quit"{emit("OK quit");break;}
    let result=(||->Result<String,String>{
     match command.as_str(){
      "ping"=>Ok("pong".into()),
      "record"=>{if store.is_none(){store=Some(Store::open(&path)?);}if !recording{if AddClipboardFormatListener(h)==0{return Err("listener".into());}recording=true;}Ok("recording".into())},
      "stop"=>{if recording{RemoveClipboardFormatListener(h);recording=false;}Ok("off".into())},
      "count"=>Ok(if let Some(s)=&store{s.count()?}else{0}.to_string()),
      "seed"=>{if recording{return Err("stop first".into());}if store.is_none(){store=Some(Store::open(&path)?);}store.as_ref().unwrap().seed()?;Ok(store.as_ref().unwrap().count()?.to_string())},
      "open"=>{if let Some(s)=&store{ui.page(s,0)?;}ShowWindow(h,5);if IsWindowVisible(h)==0{return Err("window hidden".into());}Ok("open".into())},
      "verify-media"=>{store.as_ref().ok_or("no db")?.verify_media()?;Ok("4".into())},
      "reopen"=>{if recording{return Err("stop first".into());}drop(store.take());store=Some(Store::open(&path)?);Ok(store.as_ref().unwrap().count()?.to_string())},
      _ if command.starts_with("page ")=>{let p=command[5..].parse::<usize>().map_err(|_|"page")?;Ok(ui.page(store.as_ref().ok_or("no db")?,p)?.to_string())},
      _ if command.starts_with("select ")=>{let i=command[7..].parse::<usize>().map_err(|_|"selection")?;ui.select(store.as_ref().ok_or("no db")?,i)},
      "close"=>{ShowWindow(h,0);Ok("closed".into())},
      _ if command.starts_with("search ")=>{let q=&command[7..];if !q.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'-'||b==b' '){return Err("query".into());}let s=store.as_ref().ok_or("no db")?;let (n,rows)=s.query(&format!("SELECT content FROM history WHERE instr(content,'{q}')>0 ORDER BY id DESC"))?;SetWindowTextW(edit,wide(&rows).as_ptr());Ok(n.to_string())},
      _=>Err(format!("command len={} utf8={}",command.len(),command.as_bytes().iter().take(32).map(|b|format!("{b:02X}")).collect::<Vec<_>>().join("")))
     }
    })();
    match result{Ok(s)=>emit(&format!("OK {s}")),Err(e)=>emit(&format!("ERR {e}"))}
   }else{TranslateMessage(&msg);DispatchMessageW(&msg);}
  }
  if recording{RemoveClipboardFormatListener(h);}drop(ui);DestroyWindow(h);
 }
}
