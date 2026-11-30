// Extracted from the verified Stage 2 engine. CI-only synthetic data.
use std::{ffi::c_void,path::Path};
pub mod storage;
use storage::{Part,Snapshot,Limits};
type Hwnd=*mut c_void;
#[link(name="user32")] extern "system" {
 fn GetClipboardOwner()->Hwnd; fn GetWindowThreadProcessId(h:Hwnd,p:*mut u32)->u32;
 fn OpenClipboard(h:Hwnd)->i32; fn CloseClipboard()->i32; fn GetClipboardData(f:u32)->Hwnd;
 fn GetClipboardSequenceNumber()->u32;
 fn RegisterClipboardFormatW(name:*const u16)->u32;
 fn IsClipboardFormatAvailable(f:u32)->i32;
}
#[link(name="kernel32")] extern "system" {
 fn GlobalLock(h:Hwnd)->*const u16; fn GlobalUnlock(h:Hwnd)->i32; fn GlobalSize(h:Hwnd)->usize;
}
const FORMAT_BUDGET:usize=storage::MAX_ITEM-1024;
const WIDTH:usize=320; const HEIGHT:usize=240; const TW:usize=128; const TH:usize=96;
fn image(seed:u8)->Vec<u8>{
 let mut v=vec![0u8;40+WIDTH*HEIGHT*3];v[0..4].copy_from_slice(&40u32.to_le_bytes());v[4..8].copy_from_slice(&(WIDTH as i32).to_le_bytes());v[8..12].copy_from_slice(&(HEIGHT as i32).to_le_bytes());v[12..14].copy_from_slice(&1u16.to_le_bytes());v[14..16].copy_from_slice(&24u16.to_le_bytes());v[20..24].copy_from_slice(&((WIDTH*HEIGHT*3) as u32).to_le_bytes());
 for y in 0..HEIGHT{for x in 0..WIDTH{let p=40+(y*WIDTH+x)*3;v[p]=(x%256) as u8;v[p+1]=(y%256) as u8;v[p+2]=seed;}}
 v
}
fn file_names(seed:u8)->String{format!("C:\\AppShelf-Lab\\fixture-{seed}-a.txt;C:\\AppShelf-Lab\\fixture-{seed}-b.txt")}
fn file_drop(seed:u8)->Vec<u8>{let mut v=vec![0u8;20];v[0..4].copy_from_slice(&20u32.to_le_bytes());v[16..20].copy_from_slice(&1u32.to_le_bytes());for name in file_names(seed).split(';'){for c in name.encode_utf16().chain(Some(0)){v.extend_from_slice(&c.to_le_bytes());}}v.extend_from_slice(&0u16.to_le_bytes());v}

// All extended-format fixtures are fixed and independent from runtime clipboard contents.
const UNICODE_FIXTURE:&str="APPSHELF-LAB-Юникод-🙂";
const MIXED_TEXT:&str="APPSHELF-LAB-MIXED";
const HTML:&[u8]=b"<html><body><!--StartFragment--><b>APPSHELF-LAB-HTML</b><!--EndFragment--></body></html>";
const RTF:&[u8]=br"{\rtf1\ansi APPSHELF-LAB-RTF}";
const PNG:&[u8]=&[0x89,0x50,0x4e,0x47,0x0d,0x0a,0x1a,0x0a,0x00,0x00,0x00,0x0d,0x49,0x48,0x44,0x52,0x00,0x00,0x00,0x01,0x00,0x00,0x00,0x01,0x08,0x04,0x00,0x00,0x00,0xb5,0x1c,0x0c,0x02,0x00,0x00,0x00,0x0b,0x49,0x44,0x41,0x54,0x78,0xda,0x63,0x64,0xf8,0x0f,0x00,0x01,0x05,0x01,0x01,0x27,0x18,0xe3,0x66,0x00,0x00,0x00,0x00,0x49,0x45,0x4e,0x44,0xae,0x42,0x60,0x82];
fn dibv5()->Vec<u8>{
 let mut v=vec![0u8;124+16];
 v[..4].copy_from_slice(&124u32.to_le_bytes());v[4..8].copy_from_slice(&2i32.to_le_bytes());v[8..12].copy_from_slice(&2i32.to_le_bytes());
 v[12..14].copy_from_slice(&1u16.to_le_bytes());v[14..16].copy_from_slice(&32u16.to_le_bytes());
 v[16..20].copy_from_slice(&3u32.to_le_bytes());v[20..24].copy_from_slice(&16u32.to_le_bytes());
 for (offset,mask) in [(40,0x00ff0000u32),(44,0x0000ff00),(48,0x000000ff),(52,0xff000000),(56,0x73524742),(108,4)]{v[offset..offset+4].copy_from_slice(&mask.to_le_bytes());}
 v[124..].copy_from_slice(&[0,0,255,255,0,255,0,255,255,0,0,255,255,255,255,255]);v
}
fn snapshot(parts:Vec<Part>)->Snapshot{Snapshot{source:"synthetic.exe".into(),parts}}
fn text_bytes(v:&str)->Vec<u8>{v.encode_utf16().flat_map(u16::to_le_bytes).collect()}
fn file_part(seed:u8)->Part{Part::new("files",serde_json::to_vec(&file_names(seed).split(';').collect::<Vec<_>>()).expect("fixture JSON"))}
fn format_fixtures()->Vec<Snapshot>{
 vec![
 fixture_text(UNICODE_FIXTURE),
 snapshot(vec![Part::new("html",HTML.to_vec())]),
 snapshot(vec![Part::new("rtf",RTF.to_vec())]),
 snapshot(vec![Part::new("png",PNG.to_vec())]),
 fixture_media("image",1),
 snapshot(vec![Part::new("dibv5",dibv5())]),
 fixture_media("files",1),
 snapshot(vec![Part::new("unicode",text_bytes(MIXED_TEXT)),Part::new("html",HTML.to_vec()),Part::new("rtf",RTF.to_vec()),Part::new("png",PNG.to_vec()),file_part(2)])
 ]
}
struct ClipboardGuard;
impl Drop for ClipboardGuard{fn drop(&mut self){unsafe{CloseClipboard();}}}
struct LockGuard(Hwnd);
impl Drop for LockGuard{fn drop(&mut self){unsafe{GlobalUnlock(self.0);}}}
fn registered(name:&str)->Option<u32>{
 let wide:Vec<u16>=name.encode_utf16().chain(Some(0)).collect();
 let id=unsafe{RegisterClipboardFormatW(wide.as_ptr())};(id!=0).then_some(id)
}
fn available(id:u32)->bool{unsafe{IsClipboardFormatAvailable(id)!=0}}
fn sequence()->u32{unsafe{GetClipboardSequenceNumber()}}
pub fn clipboard_sequence()->u32{sequence()}
fn owner_pid()->u32{unsafe{let mut pid=0;GetWindowThreadProcessId(GetClipboardOwner(),&mut pid);pid}}
fn read_raw(id:u32,remaining:usize)->Option<Vec<u8>>{unsafe{
 let h=GetClipboardData(id);if h.is_null(){return None;}
 let n=GlobalSize(h);if n==0||n>remaining{return None;}
 let p=GlobalLock(h);if p.is_null(){return None;}
 let _guard=LockGuard(h);Some(std::slice::from_raw_parts(p as *const u8,n).to_vec())
}}
fn trim_text(raw:&[u8],wide:bool)->Option<Vec<u8>>{
 if wide{let end=raw.chunks_exact(2).position(|c|c==[0,0])?*2;Some(raw[..end].to_vec())}
 else{Some(raw[..raw.iter().position(|&x|x==0).unwrap_or(raw.len())].to_vec())}
}
// GlobalSize can exceed the requested allocation. Retain only the verified fixture,
// and reject any nonzero trailing data rather than silently retaining unknown bytes.
fn exact_fixture(raw:&[u8],expected:&[u8])->bool{raw.starts_with(expected)&&raw[expected.len()..].iter().all(|&b|b==0)}
fn marker_allows(id:u32)->bool{!available(id)||read_raw(id,4).is_some_and(|b|b==[1,0,0,0])}
fn read_snapshot(owner:u32,expected:u32)->Option<Snapshot>{
 if owner_pid()!=owner||sequence()!=expected{return None;}
 for name in ["ExcludeClipboardContentFromMonitorProcessing","Clipboard Viewer Ignore","ClipboardViewerIgnore","KeePassClipboard"]{
  if available(registered(name)?){return None;}
 }
 for name in ["CanIncludeInClipboardHistory","CanUploadToCloudClipboard"]{if !marker_allows(registered(name)?){return None;}}
 let mut parts=Vec::new();let mut remaining=FORMAT_BUDGET;
 let html=registered("HTML Format")?;let rtf=registered("Rich Text Format")?;let png=registered("PNG")?;
 for (id,name,wide) in [(13,"unicode",true),(html,"html",false),(rtf,"rtf",false)]{
  if !available(id){continue;}
  let raw=read_raw(id,remaining)?;let data=trim_text(&raw,wide)?;
  if data.is_empty(){continue;}
  let valid=match name{
   "unicode"=>{let units=data.chunks_exact(2).map(|b|u16::from_le_bytes([b[0],b[1]])).collect::<Vec<_>>();
    String::from_utf16(&units).ok().is_some_and(|v|v==UNICODE_FIXTURE||(v.starts_with("APPSHELF-LAB-")&&v.len()<=4096&&v.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'-'||b==b' ')))},
   "html"=>data==HTML,"rtf"=>data==RTF,_=>false};
  if !valid{return None;}remaining-=data.len();parts.push(Part::new(name,data));
 }
 if available(png){
  let raw=read_raw(png,remaining)?;if !exact_fixture(&raw,PNG){return None;}
  remaining-=PNG.len();parts.push(Part::new("png",PNG.to_vec()));
 }else if available(8)||available(17){
  // Windows may synthesize DIBV5 from DIB and vice versa. Identify exact
  // explicitly supplied fixtures rather than confusing synthesized formats.
  let mut matched=None;
  if available(17){if let Some(raw)=read_raw(17,remaining){let v=dibv5();if exact_fixture(&raw,&v){matched=Some(Part::new("dibv5",v));}}}
  if matched.is_none()&&available(8){if let Some(raw)=read_raw(8,remaining){for seed in [1u8,2]{let v=image(seed);if exact_fixture(&raw,&v){matched=Some(Part::new("dib",v));break;}}}}
  let p=matched?;remaining-=p.data.len();parts.push(p);
 }
 if available(15){
  let raw=read_raw(15,remaining)?;let seed=[1u8,2].into_iter().find(|&seed|exact_fixture(&raw,&file_drop(seed)))?;
  let p=file_part(seed);if p.data.len()>remaining{return None;}parts.push(p);
 }
 if parts.is_empty()||sequence()!=expected||owner_pid()!=owner{return None;}
 Some(snapshot(parts))
}
pub struct Store(storage::Store);
fn fixture_text(value:&str)->Snapshot{snapshot(vec![Part::new("unicode",text_bytes(value))])}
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
 pub fn verify_formats(&self)->Result<(),String>{
  for (i,clip) in format_fixtures().into_iter().enumerate(){
   let encoded=storage::encode(&clip).map_err(|e|e.to_string())?;let key=storage::digest(&encoded);
   if self.0.read(&key).map_err(|e|e.to_string())?!=Some(storage::decode(&encoded).map_err(|e|e.to_string())?){return Err(format!("Format fixture {} mismatch",i+1));}
  }
  if self.0.count().map_err(|e|e.to_string())?!=8{return Err("Unexpected format fixture count".into());}Ok(())
 }
 pub fn seed(&mut self)->Result<(),String>{
  let clips=(0..4996).map(|i|fixture_text(&format!("synthetic-{i:04} {}{}","a".repeat(1800),if i==2345{" unique-marker"}else{""})));
  self.0.seed_text_lab(clips,storage::now_ms()).map_err(|e|e.to_string())
 }
}
// Return true only if the clipboard was temporarily busy. Policy and format
// rejections are terminal. The caller retains a sequence baseline across opt-in.
pub fn capture(h:Hwnd,owner:u32,expected:u32,s:&mut Store)->Result<bool,String>{
 if !allowed()||owner_pid()!=owner||sequence()!=expected{return Ok(false);}
 if unsafe{OpenClipboard(h)}==0{return Ok(true);}
 let clip={let _guard=ClipboardGuard;read_snapshot(owner,expected)};
 if let Some(clip)=clip{s.save(&clip)?;}
 Ok(false)
}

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

#[cfg(test)]mod format_tests{
 use super::*;
 #[test]fn exact_and_trim(){
  assert!(exact_fixture(b"abc\0\0",b"abc"));assert!(!exact_fixture(b"abcX",b"abc"));
  assert_eq!(trim_text(&[65,0,0,0,0,0],true),Some(vec![65,0]));
  assert_eq!(trim_text(&[65,0],true),None);
  assert_eq!(trim_text(b"abc\0ignored",false),Some(b"abc".to_vec()));
 }
 #[test]fn extended_fixtures(){
  let all=format_fixtures();assert_eq!(all.len(),8);
  let keys=all.iter().map(|s|storage::digest(&storage::encode(s).unwrap())).collect::<std::collections::HashSet<_>>();
  assert_eq!(keys.len(),8);assert_eq!(all[7].parts.len(),5);
  assert_eq!(dibv5().len(),140);
  for s in all{let bytes=storage::encode(&s).unwrap();assert_eq!(storage::decode(&bytes).unwrap().len(),s.parts.len());}
 }
}
