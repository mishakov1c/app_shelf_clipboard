// Extracted from the verified Stage 2 engine. CI-only synthetic data.
use std::{ffi::{c_char,c_void,CStr,CString},ptr::{null,null_mut},path::Path};
type Hwnd=*mut c_void; type Db=*mut c_void; type Stmt=*mut c_void;
#[link(name="user32")] extern "system" {
 fn GetClipboardOwner()->Hwnd; fn GetWindowThreadProcessId(h:Hwnd,p:*mut u32)->u32;
 fn OpenClipboard(h:Hwnd)->i32; fn CloseClipboard()->i32; fn GetClipboardData(f:u32)->Hwnd;
}
#[link(name="kernel32")] extern "system" {
 fn GlobalLock(h:Hwnd)->*const u16; fn GlobalUnlock(h:Hwnd)->i32; fn GlobalSize(h:Hwnd)->usize;
}
#[link(name="winsqlite3")] extern "C" {
 fn sqlite3_open_v2(filename:*const c_char,db:*mut Db,flags:i32,vfs:*const c_char)->i32;
 fn sqlite3_busy_timeout(db:Db,ms:i32)->i32;
 fn sqlite3_column_int64(s:Stmt,i:i32)->i64;
 fn sqlite3_open(filename:*const c_char,db:*mut Db)->i32; fn sqlite3_close(db:Db)->i32;
 fn sqlite3_exec(db:Db,sql:*const c_char,callback:*const c_void,arg:*mut c_void,error:*mut *mut c_char)->i32;
 fn sqlite3_prepare_v2(db:Db,sql:*const c_char,len:i32,stmt:*mut Stmt,tail:*mut *const c_char)->i32;
 fn sqlite3_step(s:Stmt)->i32; fn sqlite3_finalize(s:Stmt)->i32;
 fn sqlite3_column_int(s:Stmt,i:i32)->i32; fn sqlite3_column_text(s:Stmt,i:i32)->*const c_char;
}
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

pub struct Store(Db);
impl Store{
 pub fn open(path:&str)->Result<Self,String>{unsafe{
  let mut db=null_mut();let p=CString::new(path).map_err(|_|"path")?;
  if sqlite3_open(p.as_ptr(),&mut db)!=0{if !db.is_null(){sqlite3_close(db);}return Err("open".into());}
  let s=Self(db);sqlite3_busy_timeout(db,500);s.exec("PRAGMA journal_mode=DELETE; PRAGMA secure_delete=ON; CREATE TABLE IF NOT EXISTS history(id INTEGER PRIMARY KEY, content TEXT NOT NULL UNIQUE, kind TEXT NOT NULL DEFAULT 'text', payload BLOB);")?;Ok(s)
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
 pub fn count(&self)->Result<i32,String>{unsafe{
  let sql=CString::new("SELECT COUNT(*) FROM history").unwrap();let mut st=null_mut();
  if sqlite3_prepare_v2(self.0,sql.as_ptr(),-1,&mut st,null_mut())!=0{return Err("count".into());}
  let rc=sqlite3_step(st);let n=if rc==100{sqlite3_column_int(st,0)}else{-1};sqlite3_finalize(st);
  if n<0{Err("count".into())}else{Ok(n)}
 }}
 fn add(&self,value:&str)->Result<(),String>{self.exec(&format!("INSERT OR IGNORE INTO history(content) VALUES('{}')",value.replace('\'',"''")))}
 fn media(&self,kind:&str,label:&str,payload:&[u8])->Result<(),String>{self.exec(&format!("INSERT OR IGNORE INTO history(content,kind,payload) VALUES('{}','{}',X'{}')",label.replace('\'',"''"),kind,hex(payload)))}
 fn scalar(&self,sql:&str)->Result<String,String>{let (n,t)=self.query(sql)?;if n!=1{return Err("expected one row".into());}Ok(t.trim_end_matches(&['\r','\n'][..]).to_string())}
 pub fn verify_media(&self)->Result<(),String>{
  for seed in [1u8,2]{for (kind,label,data) in [("image",format!("image-{seed}"),image(seed)),("files",file_names(seed),file_drop(seed))]{
   let sql=format!("SELECT hex(payload) FROM history WHERE kind='{kind}' AND content='{}'",label.replace('\'',"''"));
   if self.scalar(&sql)?!=hex(&data){return Err("payload mismatch".into());}
  }}Ok(())
 }
 pub fn seed(&self)->Result<(),String>{
  self.exec("BEGIN; DELETE FROM history WHERE kind='text';")?;
  for i in 0..4996{let s=format!("synthetic-{i:04} {}{}", "a".repeat(1800),if i==2345{" unique-marker"}else{""});if self.add(&s).is_err(){let _=self.exec("ROLLBACK");return Err("seed".into());}}
  self.exec("COMMIT")
 }
}
impl Drop for Store{fn drop(&mut self){unsafe{sqlite3_close(self.0);}}}
pub fn capture(h:Hwnd,owner:u32,s:&Store){unsafe{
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

pub struct Row{pub id:i64,pub kind:String,pub title:String}
pub struct Detail{pub body:String,pub rgba:Option<Vec<u8>>}
pub const THUMB_WIDTH:u32=128;pub const THUMB_HEIGHT:u32=96;
impl Store {
 pub fn readonly(path:&Path)->Result<Option<Self>,String>{unsafe{
  if !path.exists(){return Ok(None);}
  let p=CString::new(path.to_str().ok_or("path")?).map_err(|_|"path")?;
  let mut db=null_mut();
  if sqlite3_open_v2(p.as_ptr(),&mut db,1,null())!=0{if !db.is_null(){sqlite3_close(db);}return Err("read only open".into());}
  sqlite3_busy_timeout(db,500);Ok(Some(Self(db)))
 }}
 pub fn rows(&self,query:&str,filter:usize)->Result<Vec<Row>,String>{unsafe{
  let kind=match filter{0=>"",1=>" AND kind='text'",2=>" AND kind='image'",3=>" AND kind='files'",_=>return Err("filter".into())};
  let q=query.chars().take(256).filter(|c|*c!='\0').collect::<String>().replace('\'',"''");
  let sql=CString::new(format!("SELECT id,kind,substr(content,1,90) FROM history WHERE instr(lower(content),lower('{q}'))>0{kind} ORDER BY id DESC LIMIT 5000")).map_err(|_|"query")?;
  let mut st=null_mut();if sqlite3_prepare_v2(self.0,sql.as_ptr(),-1,&mut st,null_mut())!=0{return Err("prepare rows".into());}
  let mut rows=Vec::new();let mut rc=sqlite3_step(st);
  while rc==100{
   let text=|i|{let p=sqlite3_column_text(st,i);if p.is_null(){String::new()}else{CStr::from_ptr(p).to_string_lossy().into_owned()}};
   rows.push(Row{id:sqlite3_column_int64(st,0),kind:text(1),title:text(2)});rc=sqlite3_step(st);
  }
  sqlite3_finalize(st);if rc!=101{return Err("read rows".into());}Ok(rows)
 }}
 pub fn detail(&self,id:i64)->Result<Detail,String>{
  let kind=self.scalar(&format!("SELECT kind FROM history WHERE id={id}"))?;
  let body=self.scalar(&format!("SELECT content FROM history WHERE id={id}"))?;
  let rgba=if kind=="image"{
   let dib=unhex(&self.scalar(&format!("SELECT hex(payload) FROM history WHERE id={id}"))?)?;
   if dib!=image(1)&&dib!=image(2){return Err("invalid image fixture".into());}
   let mut out=vec![0u8;TW*TH*4];
   for y in 0..TH{for x in 0..TW{let src=40+((HEIGHT-1-y*HEIGHT/TH)*WIDTH+x*WIDTH/TW)*3;let dst=(y*TW+x)*4;out[dst]=dib[src+2];out[dst+1]=dib[src+1];out[dst+2]=dib[src];out[dst+3]=255;}}
   Some(out)
  }else{None};
  Ok(Detail{body,rgba})
 }
}
pub fn allowed()->bool{
 std::env::var("GITHUB_ACTIONS").as_deref()==Ok("true")&&std::env::var("RUNNER_ENVIRONMENT").as_deref()==Ok("github-hosted")&&std::env::var("RUNNER_OS").as_deref()==Ok("Windows")
}
