// Extracted from the verified Stage 2 engine. CI-only synthetic data.
use std::{ffi::c_void,path::Path};
pub mod storage;
pub mod preview;
pub mod preferences;
pub mod restore;
pub mod privacy;
pub mod diagnostics;
use diagnostics::Outcome;
pub const CANDIDATE:bool=cfg!(feature="candidate");
pub const CANDIDATE_ID:&str="mishakov1c.clipboard";
pub const CANDIDATE_VERSION:&str="0.5.1";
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
const WIDTH:usize=320; const HEIGHT:usize=240;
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
pub fn owner_pid()->u32{unsafe{let mut pid=0;GetWindowThreadProcessId(GetClipboardOwner(),&mut pid);pid}}
fn read_raw(id:u32,remaining:usize)->Result<Vec<u8>,Outcome>{unsafe{
 let h=GetClipboardData(id);if h.is_null(){return Err(Outcome::Unavailable);}
 let n=GlobalSize(h);if n==0{return Err(Outcome::Unavailable);}if n>remaining{return Err(Outcome::TooLarge);}
 let p=GlobalLock(h);if p.is_null(){return Err(Outcome::Unavailable);}
 let _guard=LockGuard(h);Ok(std::slice::from_raw_parts(p as *const u8,n).to_vec())
}}
fn trim_text(raw:&[u8],wide:bool)->Option<Vec<u8>>{
 if wide{let end=raw.chunks_exact(2).position(|c|c==[0,0])?*2;Some(raw[..end].to_vec())}
 else{Some(raw[..raw.iter().position(|&x|x==0).unwrap_or(raw.len())].to_vec())}
}
// GlobalSize can exceed the requested allocation. Retain only the verified fixture,
// and reject any nonzero trailing data rather than silently retaining unknown bytes.
fn exact_fixture(raw:&[u8],expected:&[u8])->bool{raw.starts_with(expected)&&raw[expected.len()..].iter().all(|&b|b==0)}
fn parse_drop(raw:&[u8],remaining:usize)->Option<Vec<u8>>{
 let offset=u32::from_le_bytes(raw.get(..4)?.try_into().ok()?) as usize;
 // Stage 5C supports wide DROPFILES. ANSI file lists need codepage conversion.
 if offset<20||offset%2!=0||u32::from_le_bytes(raw.get(16..20)?.try_into().ok()?)!=1{return None;}
 let mut units=Vec::new();let mut paths=Vec::new();let mut end=false;let mut budget=2usize;
 for c in raw.get(offset..)?.chunks_exact(2){
  let u=u16::from_le_bytes([c[0],c[1]]);
  if u==0{
   if units.is_empty(){end=true;break;}
   budget=budget.checked_add(6*units.len()+3)?;if budget>remaining||paths.len()>=1024{return None;}
   paths.push(String::from_utf16(&units).ok()?);units.clear();
  }else{if units.len()>=32767{return None;}units.push(u);}
 }
 if !end||paths.is_empty(){return None;}
 let data=serde_json::to_vec(&paths).ok()?;(data.len()<=remaining).then_some(data)
}
fn marker_allows(id:u32)->bool{!available(id)||read_raw(id,4).is_ok_and(|b|b==[1,0,0,0])}
fn read_snapshot(owner:u32,expected:u32,general:bool)->Result<Snapshot,Outcome>{
 if owner_pid()!=owner||sequence()!=expected{return Err(Outcome::Changed);}
 for name in ["ExcludeClipboardContentFromMonitorProcessing","Clipboard Viewer Ignore","ClipboardViewerIgnore","KeePassClipboard"]{
  if available(registered(name).ok_or(Outcome::Unavailable)?){diagnostics::reason(name);return Err(Outcome::PrivateMarker);}
 }
 for name in ["CanIncludeInClipboardHistory","CanUploadToCloudClipboard"]{if !marker_allows(registered(name).ok_or(Outcome::Unavailable)?){diagnostics::reason(name);return Err(Outcome::PrivateMarker);}}
 let mut parts=Vec::new();let mut remaining=FORMAT_BUDGET;
 let html=registered("HTML Format").ok_or(Outcome::Unavailable)?;let rtf=registered("Rich Text Format").ok_or(Outcome::Unavailable)?;let png=registered("PNG").ok_or(Outcome::Unavailable)?;
 for (id,name,wide) in [(13,"unicode",true),(html,"html",false),(rtf,"rtf",false)]{
  if !available(id){continue;}
  let raw=read_raw(id,remaining)?;let data=trim_text(&raw,wide).ok_or(Outcome::Unsupported)?;
  if data.is_empty(){continue;}
  let valid=match name{
   "unicode"=>{let units=data.chunks_exact(2).map(|b|u16::from_le_bytes([b[0],b[1]])).collect::<Vec<_>>();
    String::from_utf16(&units).ok().is_some_and(|v|v==UNICODE_FIXTURE||(v.starts_with("APPSHELF-LAB-")&&v.len()<=4096&&v.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'-'||b==b' ')))},
   "html"=>data==HTML,"rtf"=>data==RTF,_=>false};
  if !general&&!valid{return Err(Outcome::Unsupported);}if name=="unicode"&&String::from_utf16(&data.chunks_exact(2).map(|b|u16::from_le_bytes([b[0],b[1]])).collect::<Vec<_>>()).is_err(){return Err(Outcome::Unsupported);}remaining-=data.len();parts.push(Part::new(name,data));
 }
 if available(png){
  let raw=read_raw(png,remaining)?;
  let data=if general{let end=preview::png_extent(&raw).ok_or(Outcome::Unsupported)?;raw[..end].to_vec()}else{if !exact_fixture(&raw,PNG){return Err(Outcome::Unsupported);}PNG.to_vec()};
  remaining-=data.len();parts.push(Part::new("png",data));
 }else if available(8)||available(17){
  // Windows may synthesize DIBV5 from DIB and vice versa. Identify exact
  // explicitly supplied fixtures rather than confusing synthesized formats.
  let mut matched=None;let mut read_failure=Outcome::Unsupported;
  if available(17){if let Ok(raw)=read_raw(17,remaining){let v=dibv5();if exact_fixture(&raw,&v){matched=Some(Part::new("dibv5",v));}}}
  if matched.is_none()&&available(8){if let Ok(raw)=read_raw(8,remaining){for seed in [1u8,2]{let v=image(seed);if exact_fixture(&raw,&v){matched=Some(Part::new("dib",v));break;}}}}
  if general&&matched.is_none(){
   for (id,name) in [(17,"dibv5"),(8,"dib")]{
    if available(id){match read_raw(id,remaining){Ok(raw)=>{if let Some(end)=preview::dib_extent(&raw){matched=Some(Part::new(name,raw[..end].to_vec()));break;}},Err(e)=>read_failure=e}}
   }
  }
  let p=matched.ok_or(read_failure)?;remaining-=p.data.len();parts.push(p);
 }
 if available(15){
  let raw=read_raw(15,remaining)?;
  let p=if general{Part::new("files",parse_drop(&raw,remaining).ok_or(Outcome::Unsupported)?)}else{let seed=[1u8,2].into_iter().find(|&seed|exact_fixture(&raw,&file_drop(seed))).ok_or(Outcome::Unsupported)?;file_part(seed)};
  if p.data.len()>remaining{return Err(Outcome::Unsupported);}parts.push(p);
 }
 if sequence()!=expected||owner_pid()!=owner{return Err(Outcome::Changed);}if parts.is_empty(){return Err(Outcome::Unsupported);}
 Ok(snapshot(parts))
}
pub struct Store(storage::Store);
fn fixture_text(value:&str)->Snapshot{snapshot(vec![Part::new("unicode",text_bytes(value))])}
fn fixture_media(kind:&str,seed:u8)->Snapshot{
 let part=if kind=="image"{Part::new("dib",image(seed))}else{Part::new("files",serde_json::to_vec(&file_names(seed).split(';').collect::<Vec<_>>()).expect("fixture JSON"))};
 Snapshot{source:"synthetic.exe".into(),parts:vec![part]}
}
impl Store{
 pub fn open(path:&str)->Result<Self,String>{if !data_path(Path::new(path)){return Err("Invalid history path".into());}storage::Store::open(Path::new(path),Limits::default()).map(Self).map_err(|e|e.to_string())}
 pub fn maintain(&mut self)->Result<(),String>{self.0.maintain(storage::now_ms()).map_err(|e|e.to_string())}
 pub fn revision(&self)->Result<i64,String>{self.0.revision().map_err(|e|e.to_string())}
 pub fn count(&self)->Result<i64,String>{self.0.count().map_err(|e|e.to_string())}
 fn save(&mut self,clip:&Snapshot)->Result<Outcome,String>{match self.0.save_outcome(clip,storage::now_ms()).map_err(|e|e.to_string())?{Some(true)=>Ok(Outcome::Saved),Some(false)=>Ok(Outcome::Duplicate),None=>Err("History quota reached".into())}}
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
pub fn capture(h:Hwnd,owner:u32,expected:u32,s:&mut Store,general:bool,policy:&privacy::Policy)->Result<Outcome,String>{
 if owner==0{return Ok(Outcome::OwnerUnknown);}
 if owner_pid()!=owner||sequence()!=expected{return Ok(Outcome::Changed);}
 if !allowed()||!capture_owner_allowed(owner){return Ok(Outcome::OwnerExcluded);}
 if let Err(e)=privacy::check(policy,owner){return Ok(e);}
 if unsafe{OpenClipboard(h)}==0{return Ok(Outcome::Busy);}
 let clip={let _guard=ClipboardGuard;privacy::check(policy,owner).and_then(|_|read_snapshot(owner,expected,general))};
 let mut clip=match clip{Ok(v)=>v,Err(e)=>return Ok(e)};
 if owner_pid()!=owner||sequence()!=expected{return Ok(Outcome::Changed);}
 if let Err(e)=privacy::check(policy,owner){return Ok(e);}
 if CANDIDATE{let Some(name)=privacy::executable(owner)else{return Ok(Outcome::OwnerUnknown);};clip.source=name;}
 s.save(&clip)
}


pub struct Row{pub id:i64,pub key:[u8;32],pub kind:String,pub title:String,pub pinned:bool,pub favorite:bool,pub source:String,pub captured:i64,pub bytes:i64,pub formats:i64}
pub struct Detail{pub body:String,pub rgba:Option<Vec<u8>>,pub image_size:Option<(u32,u32)>}
pub const THUMB_WIDTH:u32=128;pub const THUMB_HEIGHT:u32=96;
impl Store{
 pub fn readonly(path:&Path)->Result<Option<Self>,String>{if !data_path(path){return Err("Invalid history path".into());}storage::Store::readonly(path).map(|s|s.map(Self)).map_err(|e|e.to_string())}
 pub fn rows(&self,query:&str,filter:usize)->Result<Vec<Row>,String>{
  let mask=match filter{0|4|5=>0,1=>1,2=>8,3=>16,6=>32,7=>2,8=>4,_=>return Err("filter".into())};
  let rows=self.0.list(query,mask,filter==4,filter==5).map_err(|e|e.to_string())?;
  Ok(rows.into_iter().map(|r|{
   let kind=if r.formats&8!=0{"image"}else if r.formats&16!=0{"files"}else{"text"};
   let title=if r.summary.is_empty(){"Image".into()}else{r.summary.chars().take(90).collect()};
   Row{id:r.id,key:r.key,kind:kind.into(),title,pinned:r.pinned,favorite:r.favorite,source:r.source,captured:r.captured,bytes:r.bytes,formats:r.formats}
  }).collect())
 }
 pub fn detail(&self,id:i64)->Result<Detail,String>{
  let parts=self.0.read_id(id).map_err(|e|e.to_string())?.ok_or("Missing history entry")?;Self::describe_parts(parts)
 }
 pub fn parts(&self,key:&[u8;32])->Result<Vec<Part>,String>{
  self.0.read(key).map_err(|e|e.to_string())?.ok_or("Missing history entry".into())
 }
 pub fn restore_fixture(&self,kind:&str)->Result<Vec<Part>,String>{
  if CANDIDATE||!lab_allowed(){return Err("Test fixture unavailable".into());}
  let clip=match kind{"mixed"=>format_fixtures().pop().ok_or("Missing fixture")?,"unicode"=>fixture_text(UNICODE_FIXTURE),_=>return Err("Unknown fixture".into())};
  let key=storage::digest(&storage::encode(&clip).map_err(|e|e.to_string())?);self.parts(&key)
 }
 pub fn export_png(&self,path:&Path,key:&[u8;32],format:&str)->Result<String,String>{
  if !allowed()||!data_path(path){return Err("Invalid export path".into());}
  let part=self.parts(key)?.into_iter().find(|p|p.format==format).ok_or("Missing image")?;
  let data=match format{"png"=>{preview::png_thumb(&part.data).ok_or("Invalid PNG")?;part.data},"dib"|"dibv5"=>preview::dib_png(&part.data).ok_or("Unsupported image")?,_=>return Err("Not an image".into())};
  let parent=path.parent().ok_or("Missing directory")?;
  let name=format!("export-{}-{}.png",storage::now_ms(),std::process::id());
  use std::io::Write;
  let dest=parent.join(&name);
  let mut f=std::fs::OpenOptions::new().write(true).create_new(true).open(&dest).map_err(|_|"Cannot create export")?;
  if f.write_all(&data).and_then(|_|f.sync_all()).is_err(){drop(f);let _=std::fs::remove_file(dest);return Err("Export write failed".into());}
  Ok(name)
 }
 pub fn part_names(&self,key:&[u8;32])->Result<Vec<String>,String>{
  let p=self.0.read(key).map_err(|e|e.to_string())?.ok_or("Missing history entry")?;
  Ok(p.into_iter().map(|p|p.format).collect())
 }
 pub fn detail_part(&self,key:&[u8;32],format:&str)->Result<Detail,String>{
  let p=self.0.read(key).map_err(|e|e.to_string())?.ok_or("Missing history entry")?;
  Self::describe_parts_mode(vec![p.into_iter().find(|p|p.format==format).ok_or("Missing format")?],true)
 }
 pub fn detail_key(&self,key:&[u8;32])->Result<Detail,String>{
  let parts=self.0.read(key).map_err(|e|e.to_string())?.ok_or("Missing history entry")?;Self::describe_parts(parts)
 }
 fn describe_parts(parts:Vec<Part>)->Result<Detail,String>{Self::describe_parts_mode(parts,false)}
 fn describe_parts_mode(parts:Vec<Part>,full:bool)->Result<Detail,String>{
  let mut body=String::new();let mut rgba=None;let mut image_size=None;
  // Render text as plain text, never as active HTML/RTF.
  for p in &parts{
   if let Some(text)=storage::text_part(p).map_err(|e|e.to_string())?{
    if !body.is_empty(){body.push_str("\n\n");}body.push_str(&text.chars().take(32768).collect::<String>());
   }
   if matches!(p.format.as_str(),"png"|"dib"|"dibv5"){
    if full{
     if let Some((w,h,pixels))=if p.format=="png"{preview::png_rgba(&p.data)}else{preview::dib_rgba(&p.data)}{image_size=Some((w,h));rgba=Some(pixels);}
    }else if let Some(pixels)=if p.format=="png"{preview::png_thumb(&p.data)}else{preview::dib_thumb(&p.data)}{image_size=Some((THUMB_WIDTH,THUMB_HEIGHT));rgba=Some(pixels);}
   }
  }
  Ok(Detail{body,rgba,image_size})
 }
 pub fn modify(path:&Path,key:&[u8;32],action:u8,value:bool)->Result<(),String>{
  if !allowed()||!data_path(path){return Err("Invalid lab path".into());}
  let mut s=storage::Store::existing_writer(path).map_err(|e|e.to_string())?;
  match action{0=>s.set_flag(key,true,value),1=>s.set_flag(key,false,value),2=>s.delete(key),3=>s.clear(false),4=>s.clear(true),_=>return Err("Invalid operation".into())}.map_err(|e|e.to_string())
 }
 pub fn verify_general(&self)->Result<(),String>{
  let clip=snapshot(vec![Part::new("unicode",text_bytes("Строка №42 🦀")),Part::new("html",b"<b>arbitrary test</b>".to_vec()),Part::new("rtf",br"{\rtf1 arbitrary test}".to_vec()),file_part(1)]);
  let bytes=storage::encode(&clip).map_err(|e|e.to_string())?;let key=storage::digest(&bytes);
  if self.0.count().map_err(|e|e.to_string())?!=1||self.0.read(&key).map_err(|e|e.to_string())?!=Some(storage::decode(&bytes).map_err(|e|e.to_string())?){return Err("General fixture mismatch".into());}
  Ok(())
 }
}
// Canonicalize existing ancestors; never allow a symlink/reparse redirect outside
// the disposable roots. Refuse a symlink database itself.
pub fn lab_data_path(path:&Path)->bool{
 if path.file_name().and_then(|p|p.to_str())!=Some("lab-history.sqlite")||path.components().any(|p|matches!(p,std::path::Component::ParentDir)){return false;}
 if let Ok(meta)=std::fs::symlink_metadata(path){if meta.file_type().is_symlink()||!meta.is_file(){return false;}}
 let Some(parent)=path.parent()else{return false;};
 let Some(existing)=parent.ancestors().find(|p|p.exists())else{return false;};
 let Ok(canonical)=existing.canonicalize()else{return false;};
 let roots=[std::env::var_os("RUNNER_TEMP").map(std::path::PathBuf::from),std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from)];
 roots.into_iter().flatten().any(|r|path.starts_with(&r)&&r.canonicalize().is_ok_and(|r|canonical.starts_with(&r)))
}

pub fn candidate_path(path:&Path)->bool{
 use std::{path::Component,os::windows::fs::MetadataExt};
 if !path.is_absolute()||path.file_name().and_then(|p|p.to_str())!=Some("history.sqlite")||path.components().any(|p|matches!(p,Component::ParentDir|Component::CurDir)){return false;}
 let Some(dir)=path.parent()else{return false;};
 if dir.file_name().and_then(|p|p.to_str())!=Some(CANDIDATE_ID)||dir.parent().and_then(Path::file_name).and_then(|p|p.to_str())!=Some("Data")||dir.parent().and_then(Path::parent).and_then(Path::file_name).and_then(|p|p.to_str())!=Some("Plugins"){return false;}
 // The AppShelf package store creates this directory before hello. Never
 // create arbitrary profile roots or traverse junctions/symlinks.
 for ancestor in dir.ancestors(){
  let Ok(m)=std::fs::symlink_metadata(ancestor)else{return false;};
  if !m.is_dir()||m.file_attributes()&0x400!=0{return false;}
 }
 for file in ["history.sqlite","history.sqlite-journal","history.sqlite-wal","history.sqlite-shm"]{
  match std::fs::symlink_metadata(dir.join(file)){
   Ok(m) if !m.is_file()||m.file_attributes()&0x400!=0=>return false,
   Err(e) if e.kind()!=std::io::ErrorKind::NotFound=>return false,_=>{}
  }
 }
 true
}
pub fn data_path(path:&Path)->bool{if CANDIDATE{candidate_path(path)}else{lab_data_path(path)}}
pub fn test_owner()->Option<u32>{if !lab_allowed(){return None;}std::env::var("APPSHELF_LAB_OWNER").ok()?.parse::<u32>().ok().filter(|p|*p!=0)}
pub fn capture_owner_allowed(owner:u32)->bool{owner!=0&&if CANDIDATE&&!lab_allowed(){true}else{test_owner()==Some(owner)}}
pub fn allowed()->bool{CANDIDATE||lab_allowed()}
pub fn lab_allowed()->bool{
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
  assert!(preview::dib_thumb(&dibv5()).is_some());assert!(preview::dib_thumb(&image(1)).is_some());assert_eq!(preview::png_extent(PNG),Some(PNG.len()));assert!(preview::png_thumb(PNG).is_some());
  assert_eq!(parse_drop(&file_drop(1),1024).unwrap(),file_part(1).data);assert!(parse_drop(&file_drop(1)[..21],1024).is_none());
  for s in all{let bytes=storage::encode(&s).unwrap();assert_eq!(storage::decode(&bytes).unwrap().len(),s.parts.len());}
 }
}
