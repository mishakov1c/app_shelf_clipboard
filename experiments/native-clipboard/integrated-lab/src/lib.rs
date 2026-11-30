// Extracted from the verified Stage 2 engine. CI-only synthetic data.
use std::{ffi::c_void,path::Path};
pub mod storage;
use storage::{Part,Snapshot,Limits};
type Hwnd=*mut c_void;
#[link(name="user32")] extern "system" {
 fn GetClipboardOwner()->Hwnd; fn GetWindowThreadProcessId(h:Hwnd,p:*mut u32)->u32;
 fn OpenClipboard(h:Hwnd)->i32; fn CloseClipboard()->i32; fn GetClipboardData(f:u32)->Hwnd;
}
#[link(name="kernel32")] extern "system" {
 fn GlobalLock(h:Hwnd)->*const u16; fn GlobalUnlock(h:Hwnd)->i32; fn GlobalSize(h:Hwnd)->usize;
}
const WIDTH:usize=320; const HEIGHT:usize=240; const TW:usize=128; const TH:usize=96;
fn image(seed:u8)->Vec<u8>{
 let mut v=vec![0u8;40+WIDTH*HEIGHT*3];v[0..4].copy_from_slice(&40u32.to_le_bytes());v[4..8].copy_from_slice(&(WIDTH as i32).to_le_bytes());v[8..12].copy_from_slice(&(HEIGHT as i32).to_le_bytes());v[12..14].copy_from_slice(&1u16.to_le_bytes());v[14..16].copy_from_slice(&24u16.to_le_bytes());v[20..24].copy_from_slice(&((WIDTH*HEIGHT*3) as u32).to_le_bytes());
 for y in 0..HEIGHT{for x in 0..WIDTH{let p=40+(y*WIDTH+x)*3;v[p]=(x%256) as u8;v[p+1]=(y%256) as u8;v[p+2]=seed;}}
 v
}
fn file_names(seed:u8)->String{format!("C:\\AppShelf-Lab\\fixture-{seed}-a.txt;C:\\AppShelf-Lab\\fixture-{seed}-b.txt")}
fn file_drop(seed:u8)->Vec<u8>{let mut v=vec![0u8;20];v[0..4].copy_from_slice(&20u32.to_le_bytes());v[16..20].copy_from_slice(&1u32.to_le_bytes());for name in file_names(seed).split(';'){for c in name.encode_utf16().chain(Some(0)){v.extend_from_slice(&c.to_le_bytes());}}v.extend_from_slice(&0u16.to_le_bytes());v}

pub struct Store(storage::Store);
fn fixture_text(value:&str)->Snapshot{Snapshot{source:"synthetic.exe".into(),parts:vec![Part::new("unicode",value.encode_utf16().flat_map(u16::to_le_bytes).collect())]}}
fn fixture_media(kind:&str,seed:u8)->Snapshot{
 let part=if kind=="image"{Part::new("dib",image(seed))}else{Part::new("files",serde_json::to_vec(&file_names(seed).split(';').collect::<Vec<_>>()).expect("fixture JSON"))};
 Snapshot{source:"synthetic.exe".into(),parts:vec![part]}
}
impl Store{
 pub fn open(path:&str)->Result<Self,String>{storage::Store::open(Path::new(path),Limits::default()).map(Self).map_err(|e|e.to_string())}
 pub fn count(&self)->Result<i64,String>{self.0.count().map_err(|e|e.to_string())}
 fn save(&mut self,clip:&Snapshot)->Result<(),String>{if self.0.save(clip,storage::now_ms()).map_err(|e|e.to_string())?{Ok(())}else{Err("History quota reached".into())}}
 pub fn verify_media(&self)->Result<(),String>{
  for seed in [1u8,2]{for kind in ["image","files"]{
   let clip=fixture_media(kind,seed);let key=storage::digest(&storage::encode(&clip).map_err(|e|e.to_string())?);
   if self.0.read(&key).map_err(|e|e.to_string())?!=Some(clip.parts){return Err("Media mismatch".into());}
  }}Ok(())
 }
 pub fn seed(&mut self)->Result<(),String>{
  let clips=(0..4996).map(|i|fixture_text(&format!("synthetic-{i:04} {}{}","a".repeat(1800),if i==2345{" unique-marker"}else{""})));
  self.0.seed_text_lab(clips,storage::now_ms()).map_err(|e|e.to_string())
 }
}
pub fn capture(h:Hwnd,owner:u32,s:&mut Store)->Result<(),String>{unsafe{
 let mut clips=Vec::new();
 let mut pid=0;GetWindowThreadProcessId(GetClipboardOwner(),&mut pid);
 if pid!=owner || OpenClipboard(h)==0{return Ok(());}
 pid=0;GetWindowThreadProcessId(GetClipboardOwner(),&mut pid);if pid!=owner{CloseClipboard();return Ok(());}
 // Only exact generated fixtures from the verified writer PID are retained.
 for (format,kind) in [(8u32,"image"),(15u32,"files")] {
  let mem=GetClipboardData(format);if mem.is_null(){continue;}
  let size=GlobalSize(mem);if size==0||size>1024*1024{continue;}
  let ptr=GlobalLock(mem);if ptr.is_null(){continue;}
  let bytes=std::slice::from_raw_parts(ptr as *const u8,size);
  for seed in [1u8,2]{let expected=if format==8{image(seed)}else{file_drop(seed)};
   if bytes.starts_with(&expected){clips.push(fixture_media(kind,seed));break;}
  }
  GlobalUnlock(mem);
 }
 let mem=GetClipboardData(13);
 if !mem.is_null(){let n=GlobalSize(mem)/2;if n>0&&n<=8192{
  let p=GlobalLock(mem);if !p.is_null(){
   let units=std::slice::from_raw_parts(p,n);let len=units.iter().position(|x|*x==0);
   if let Some(len)=len {if let Ok(value)=String::from_utf16(&units[..len]){
     if value.starts_with("APPSHELF-LAB-")&&value.len()<=4096&&value.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'-'||b==b' '){clips.push(fixture_text(&value));}
   }}
   GlobalUnlock(mem);
  }
 }}
 CloseClipboard();
 // No SQLite writes while holding the system clipboard open.
 for clip in clips{s.save(&clip)?;}Ok(())
}}

pub struct Row{pub id:i64,pub kind:String,pub title:String}
pub struct Detail{pub body:String,pub rgba:Option<Vec<u8>>}
pub const THUMB_WIDTH:u32=128;pub const THUMB_HEIGHT:u32=96;
impl Store{
 pub fn readonly(path:&Path)->Result<Option<Self>,String>{storage::Store::readonly(path).map(|s|s.map(Self)).map_err(|e|e.to_string())}
 pub fn rows(&self,query:&str,filter:usize)->Result<Vec<Row>,String>{
  let mask=match filter{0=>0,1=>1,2=>8,3=>16,_=>return Err("filter".into())};
  let rows=self.0.list(query,mask,false,false).map_err(|e|e.to_string())?;
  Ok(rows.into_iter().map(|r|{
   let kind=if r.formats&8!=0{"image"}else if r.formats&16!=0{"files"}else{"text"};
   let title=if r.summary.is_empty(){"Image".into()}else{r.summary.chars().take(90).collect()};
   Row{id:r.id,kind:kind.into(),title}
  }).collect())
 }
 pub fn detail(&self,id:i64)->Result<Detail,String>{
  let parts=self.0.read_id(id).map_err(|e|e.to_string())?.ok_or("Missing history entry")?;
  let mut body=String::new();let mut rgba=None;
  for p in parts{
   if let Some(text)=storage::text_part(&p).map_err(|e|e.to_string())?{body.push_str(&text);}
   if p.format=="dib"{
    let dib=p.data;if dib!=image(1)&&dib!=image(2){return Err("Invalid synthetic image".into());}
    let mut out=vec![0u8;TW*TH*4];
    for y in 0..TH{for x in 0..TW{let src=40+((HEIGHT-1-y*HEIGHT/TH)*WIDTH+x*WIDTH/TW)*3;let dst=(y*TW+x)*4;out[dst]=dib[src+2];out[dst+1]=dib[src+1];out[dst+2]=dib[src];out[dst+3]=255;}}
    rgba=Some(out);if body.is_empty(){body="Image".into();}
   }
  }
  Ok(Detail{body,rgba})
 }
}
pub fn allowed()->bool{
 std::env::var("GITHUB_ACTIONS").as_deref()==Ok("true")&&std::env::var("RUNNER_ENVIRONMENT").as_deref()==Ok("github-hosted")&&std::env::var("RUNNER_OS").as_deref()==Ok("Windows")
}
