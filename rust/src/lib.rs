// Extracted from the verified Stage 2 engine. CI-only synthetic data.
use std::{ffi::c_void,path::Path};
pub mod storage;
pub mod preview;
pub mod preferences;
pub mod restore;
pub mod privacy;
pub mod diagnostics;
pub mod manager_requests;
pub mod format_labels;
pub mod window_focus;
#[cfg(not(feature="candidate"))]
pub mod lab_startup;
use diagnostics::Outcome;
pub const CANDIDATE:bool=cfg!(feature="candidate");
pub const CANDIDATE_ID:&str="mishakov1c.clipboard";
pub const CANDIDATE_VERSION:&str="1.0.0";
pub const TEST_BUILD_ID:&str=CANDIDATE_VERSION;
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
 fn GetLastError()->u32; fn SetLastError(error:u32);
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
 #[cfg(test)]if synthetic_clipboard::enabled(){return Some(synthetic_clipboard::id(name));}
 let wide:Vec<u16>=name.encode_utf16().chain(Some(0)).collect();
 let id=unsafe{RegisterClipboardFormatW(wide.as_ptr())};(id!=0).then_some(id)
}
fn available(id:u32)->bool{
 #[cfg(test)]if let Some(value)=synthetic_clipboard::available(id){return value;}
 unsafe{IsClipboardFormatAvailable(id)!=0}
}
fn sequence()->u32{
 #[cfg(test)]if let Some((_,seq))=synthetic_clipboard::identity(){return seq;}
 unsafe{GetClipboardSequenceNumber()}
}
pub fn clipboard_sequence()->u32{sequence()}
pub fn owner_pid()->u32{
 #[cfg(test)]if let Some((owner,_))=synthetic_clipboard::identity(){return owner;}
 unsafe{let mut pid=0;GetWindowThreadProcessId(GetClipboardOwner(),&mut pid);pid}
}
fn read_raw(id:u32,remaining:usize)->Result<Vec<u8>,Outcome>{unsafe{
 #[cfg(test)]if let Some(result)=synthetic_clipboard::raw(id){
  let bytes=result?;if bytes.is_empty(){return Err(Outcome::Unavailable);}
  return if bytes.len()>remaining{Err(Outcome::TooLarge)}else{Ok(bytes)};
 }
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
fn marker_state(id:u32)->diagnostics::MarkerState{unsafe{
 #[cfg(test)]if synthetic_clipboard::enabled(){
  if !available(id){return diagnostics::MarkerState::Absent;}
  return match synthetic_clipboard::raw(id).unwrap(){
   Ok(bytes)=>diagnostics::classify_marker(Ok(bytes.len()),||Ok(bytes[..4].try_into().unwrap())),
   Err(_)=>diagnostics::MarkerState::ReadError
  };
 }
 if !available(id){return diagnostics::MarkerState::Absent;}
 let h=GetClipboardData(id);if h.is_null(){return diagnostics::MarkerState::ReadError;}
 SetLastError(0);let size=GlobalSize(h);
 let size=if size==0&&GetLastError()!=0{Err(())}else{Ok(size)};
 diagnostics::classify_marker(size,||{
  let p=GlobalLock(h);if p.is_null(){return Err(());}
  let _guard=LockGuard(h);let mut bytes=[0;4];std::ptr::copy_nonoverlapping(p as *const u8,bytes.as_mut_ptr(),4);Ok(bytes)
 })
}}
// A fresh snapshot is retried first; only the final attempt may omit unavailable formats.
fn optional_format(result:Result<Vec<u8>,Outcome>,partial:bool,format:u8)->Result<Option<Vec<u8>>,Outcome>{
 match result{Ok(bytes)=>Ok(Some(bytes)),Err(Outcome::Unavailable) if partial=>{diagnostics::omit(format);Ok(None)},Err(e)=>Err(e)}
}
fn read_snapshot(owner:u32,expected:u32,general:bool,partial:bool)->Result<Snapshot,Outcome>{
 if owner_pid()!=owner||sequence()!=expected{return Err(Outcome::Changed);}
 for name in ["ExcludeClipboardContentFromMonitorProcessing","Clipboard Viewer Ignore","ClipboardViewerIgnore","KeePassClipboard"]{
  if available(registered(name).ok_or(Outcome::Unavailable)?){diagnostics::reason(name);return Err(Outcome::PrivateMarker);}
 }
 let rdp=CANDIDATE&&!lab_allowed()&&privacy::verified_rdp_owner(owner);
 diagnostics::check_markers_for_source(rdp,|index|registered(diagnostics::MARKER_NAMES[index]).map(marker_state).ok_or(Outcome::Unavailable))?;
 let mut parts=Vec::new();let mut remaining=FORMAT_BUDGET;
 let html=registered("HTML Format").ok_or(Outcome::Unavailable)?;let rtf=registered("Rich Text Format").ok_or(Outcome::Unavailable)?;let png=registered("PNG").ok_or(Outcome::Unavailable)?;
 for (id,name,wide) in [(13,"unicode",true),(html,"html",false),(rtf,"rtf",false)]{
  if !available(id){continue;}
  let mask=match name{"unicode"=>1,"html"=>2,_=>4};
  let Some(raw)=optional_format(read_raw(id,remaining),partial,mask)?else{continue;};let data=trim_text(&raw,wide).ok_or(Outcome::Unsupported)?;
  if data.is_empty(){continue;}
  let valid=match name{
   "unicode"=>{let units=data.chunks_exact(2).map(|b|u16::from_le_bytes([b[0],b[1]])).collect::<Vec<_>>();
    String::from_utf16(&units).ok().is_some_and(|v|v==UNICODE_FIXTURE||(v.starts_with("APPSHELF-LAB-")&&v.len()<=4096&&v.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'-'||b==b' ')))},
   "html"=>data==HTML,"rtf"=>data==RTF,_=>false};
  if !general&&!valid{return Err(Outcome::Unsupported);}if name=="unicode"&&String::from_utf16(&data.chunks_exact(2).map(|b|u16::from_le_bytes([b[0],b[1]])).collect::<Vec<_>>()).is_err(){return Err(Outcome::Unsupported);}remaining-=data.len();parts.push(Part::new(name,data));
 }
  let mut has_png=false;
  if available(png){if let Some(raw)=optional_format(read_raw(png,remaining),partial,8)?{
  let data=if general{let end=preview::png_extent(&raw).ok_or(Outcome::Unsupported)?;raw[..end].to_vec()}else{if !exact_fixture(&raw,PNG){return Err(Outcome::Unsupported);}PNG.to_vec()};
   remaining-=data.len();parts.push(Part::new("png",data));has_png=true;
  }}
  if !has_png&&(available(8)||available(17)){
  // Windows may synthesize DIBV5 from DIB and vice versa. Identify exact
  // explicitly supplied fixtures rather than confusing synthesized formats.
   let mut matched=None;let mut read_failure=Outcome::Unsupported;let mut unavailable=false;let mut readable=false;
  if available(17){if let Ok(raw)=read_raw(17,remaining){let v=dibv5();if exact_fixture(&raw,&v){matched=Some(Part::new("dibv5",v));}}}
  if matched.is_none()&&available(8){if let Ok(raw)=read_raw(8,remaining){for seed in [1u8,2]{let v=image(seed);if exact_fixture(&raw,&v){matched=Some(Part::new("dib",v));break;}}}}
  if general&&matched.is_none(){
    for (id,name) in [(17,"dibv5"),(8,"dib")]{
     if available(id){match read_raw(id,remaining){Ok(raw)=>{readable=true;if let Some(end)=preview::dib_extent(&raw){matched=Some(Part::new(name,raw[..end].to_vec()));break;}},Err(e)=>{unavailable|=e==Outcome::Unavailable;if read_failure==Outcome::Unsupported||e!=Outcome::Unavailable{read_failure=e;}}}}
   }
  }
   if let Some(p)=matched{remaining-=p.data.len();parts.push(p);}
   else if general&&partial&&unavailable&&!readable&&read_failure==Outcome::Unavailable{diagnostics::omit(8);}
   else{return Err(if readable{Outcome::Unsupported}else{read_failure});}
 }
 if available(15){
   if let Some(raw)=optional_format(read_raw(15,remaining),partial,16)?{
  let p=if general{Part::new("files",parse_drop(&raw,remaining).ok_or(Outcome::Unsupported)?)}else{let seed=[1u8,2].into_iter().find(|&seed|exact_fixture(&raw,&file_drop(seed))).ok_or(Outcome::Unsupported)?;file_part(seed)};
   if p.data.len()>remaining{return Err(Outcome::Unsupported);}parts.push(p);}
 }
  if sequence()!=expected||owner_pid()!=owner{return Err(Outcome::Changed);}if parts.is_empty(){return Err(if diagnostics::omitted()!=0{Outcome::Unavailable}else{Outcome::Unsupported});}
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
// Busy/changed/unavailable snapshots are retried by the caller. Policy, malformed
// formats and size failures remain terminal; only the final attempt may omit unavailable data.
pub fn capture(h:Hwnd,owner:u32,expected:u32,s:&mut Store,general:bool,policy:&privacy::Policy,partial:bool)->Result<Outcome,String>{
 if owner==0{
  diagnostics::reason(if unsafe{GetClipboardOwner()}.is_null(){"owner_window_missing"}else{"owner_pid_unavailable"});
  return Ok(Outcome::OwnerUnknown);
 }
 if owner_pid()!=owner||sequence()!=expected{return Ok(Outcome::Changed);}
 if !allowed()||!capture_owner_allowed(owner){return Ok(Outcome::OwnerExcluded);}
 if let Err(e)=privacy::check(policy,owner){return Ok(e);}
 if unsafe{OpenClipboard(h)}==0{return Ok(Outcome::Busy);}
 let clip={let _guard=ClipboardGuard;privacy::check(policy,owner).and_then(|_|read_snapshot(owner,expected,general,partial))};
 let mut clip=match clip{Ok(v)=>v,Err(e)=>return Ok(e)};
 if owner_pid()!=owner||sequence()!=expected{return Ok(Outcome::Changed);}
 if let Err(e)=privacy::check(policy,owner){return Ok(e);}
 if diagnostics::used_rdp_override()&&!privacy::verified_rdp_owner(owner){return Ok(Outcome::Changed);}
 if CANDIDATE{let Some(name)=privacy::executable(owner)else{diagnostics::reason("owner_process_unavailable");return Ok(Outcome::OwnerUnknown);};clip.source=name;}
 s.save(&clip)
}


pub struct Row{pub id:i64,pub key:[u8;32],pub kind:String,pub title:String,pub pinned:bool,pub favorite:bool,pub source:String,pub captured:i64,pub bytes:i64,pub formats:i64,pub format_names:Vec<String>}
pub struct Detail{pub body:String,pub rgba:Option<Vec<u8>>,pub image_size:Option<(u32,u32)>}
pub const THUMB_WIDTH:u32=128;pub const THUMB_HEIGHT:u32=96;
pub fn history_filter_mask(filter:usize)->Result<i64,String>{
 match filter{0|4|5=>Ok(0),1=>Ok(1),2=>Ok(8),3=>Ok(16),6=>Ok(32),7=>Ok(2),8=>Ok(4),_=>Err("filter".into())}
}
impl Store{
 pub fn readonly(path:&Path)->Result<Option<Self>,String>{if !data_path(path){return Err("Invalid history path".into());}storage::Store::readonly(path).map(|s|s.map(Self)).map_err(|e|e.to_string())}
 pub fn rows(&self,query:&str,filter:usize)->Result<Vec<Row>,String>{
  let mask=history_filter_mask(filter)?;
  let rows=self.0.list(query,mask,filter==4,filter==5).map_err(|e|e.to_string())?;
  Ok(Self::map_rows(rows))
 }
 pub fn first_page(&self,limit:usize)->Result<(Vec<Row>,usize),String>{
  let (rows,total)=self.0.first_page(limit).map_err(|e|e.to_string())?;
  Ok((Self::map_rows(rows),total))
 }
 fn map_rows(rows:Vec<storage::Metadata>)->Vec<Row>{
  rows.into_iter().map(|r|{
   let kind=if r.formats&8!=0{"image"}else if r.formats&16!=0{"files"}else{"text"};
   let title=if r.summary.is_empty(){"Image".into()}else{r.summary.chars().take(90).collect()};
   Row{id:r.id,key:r.key,kind:kind.into(),title,pinned:r.pinned,favorite:r.favorite,source:r.source,captured:r.captured,bytes:r.bytes,formats:r.formats,format_names:Vec::new()}
  }).collect()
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
 pub fn list_format_names(&self,key:&[u8;32])->Result<Vec<String>,String>{
  self.0.format_names(key).map_err(|e|e.to_string())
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
 // Read through the existing guarded profile; never create or migrate a file for a preview.
 pub fn preview_cleanup(path:&Path,days:u8)->Result<storage::CleanupPlan,String>{
  if !allowed(){return Err("Cleanup unavailable".into());}
  match Self::readonly(path)?{
   Some(s)=>s.0.preview_cleanup(days,storage::now_ms()),
   None=>storage::CleanupPlan::empty(days)
  }.map_err(|e|e.to_string())
 }
 pub fn confirm_cleanup(path:&Path,reviewed:&storage::CleanupPlan)->Result<Option<storage::CleanupPlan>,String>{
  if !allowed()||!data_path(path){return Err("Invalid history path".into());}
  storage::Store::existing_writer(path).and_then(|mut s|s.confirm_cleanup(reviewed,storage::now_ms())).map_err(|e|e.to_string())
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

#[cfg(test)]mod synthetic_clipboard{
 use super::*;
 use std::{cell::RefCell,collections::HashMap};
 #[derive(Default)]pub struct Data{pub owner:u32,pub seq:u32,pub formats:HashMap<u32,Result<Vec<u8>,Outcome>>,pub reads:usize,pub change_after:Option<usize>}
 thread_local!{static DATA:RefCell<Option<Data>>=const{RefCell::new(None)};}
 pub fn enabled()->bool{DATA.with(|v|v.borrow().is_some())}
 pub fn id(name:&str)->u32{
  let names=["ExcludeClipboardContentFromMonitorProcessing","Clipboard Viewer Ignore","ClipboardViewerIgnore","KeePassClipboard","CanIncludeInClipboardHistory","CanUploadToCloudClipboard","HTML Format","Rich Text Format","PNG"];
  0xc000+names.iter().position(|v|*v==name).expect("known synthetic format") as u32
 }
  pub fn identity()->Option<(u32,u32)>{DATA.with(|v|v.borrow().as_ref().map(|m|(m.owner,m.seq)))}
 pub fn available(id:u32)->Option<bool>{DATA.with(|v|v.borrow().as_ref().map(|m|m.formats.contains_key(&id)))}
 pub fn raw(id:u32)->Option<Result<Vec<u8>,Outcome>>{DATA.with(|v|{
  let mut state=v.borrow_mut();let m=state.as_mut()?;m.reads+=1;
  if m.change_after==Some(m.reads){m.owner+=1;m.seq+=1;}
  Some(m.formats.get(&id).cloned().unwrap_or(Err(Outcome::Unavailable)))
 })}
 struct Guard;
 impl Drop for Guard{fn drop(&mut self){DATA.with(|v|*v.borrow_mut()=None);diagnostics::clear_reason();}}
 fn run(data:Data,test:impl FnOnce()){
  DATA.with(|v|{assert!(v.borrow().is_none());*v.borrow_mut()=Some(data);});let _guard=Guard;diagnostics::clear_reason();test();
 }
 fn text(value:&str)->Vec<u8>{value.encode_utf16().chain(Some(0)).flat_map(u16::to_le_bytes).collect()}
 fn data()->Data{let mut m=Data{owner:41,seq:17,..Default::default()};m.formats.insert(13,Ok(text("synthetic-text")));m}
 #[test]fn transient_additional_format_preserves_text_only_on_final_attempt(){
  let mut m=data();m.formats.insert(id("HTML Format"),Err(Outcome::Unavailable));
  run(m,||{
   assert_eq!(read_snapshot(41,17,true,false).err(),Some(Outcome::Unavailable));
   diagnostics::clear_reason();let clip=read_snapshot(41,17,true,true).unwrap();
   assert_eq!(clip.parts,vec![Part::new("unicode",text_bytes("synthetic-text"))]);assert_eq!(diagnostics::omitted(),2);
   let encoded=storage::encode(&clip).unwrap();assert_eq!(storage::decode(&encoded).unwrap(),clip.parts);
  });
 }
 #[test]fn partial_snapshot_rejects_owner_or_sequence_change(){
  let mut m=data();m.formats.insert(id("HTML Format"),Err(Outcome::Unavailable));m.change_after=Some(2);
  run(m,||assert_eq!(read_snapshot(41,17,true,true).err(),Some(Outcome::Changed)));
 }
 #[test]fn privacy_flags_still_block_partial_capture_before_content(){
  for name in diagnostics::MARKER_NAMES{for bytes in [vec![0;4],vec![2,0,0,0],vec![1],vec![0;8]]{
   let mut m=data();m.formats.insert(id(name),Ok(bytes));
   run(m,||{
    assert_eq!(read_snapshot(41,17,true,true).err(),Some(Outcome::PrivateMarker));
    assert_eq!(DATA.with(|v|v.borrow().as_ref().unwrap().reads),1);
   });
  }}
 }
 #[test]fn malformed_oversized_and_empty_snapshots_are_not_saved_as_partial(){
  let mut m=data();m.formats.insert(13,Ok(vec![0,0xd8,0,0]));
  run(m,||assert_eq!(read_snapshot(41,17,true,true).err(),Some(Outcome::Unsupported)));
  let mut m=data();m.formats.insert(id("HTML Format"),Err(Outcome::TooLarge));
  run(m,||assert_eq!(read_snapshot(41,17,true,true).err(),Some(Outcome::TooLarge)));
  let mut m=data();m.formats.insert(13,Err(Outcome::Unavailable));
  run(m,||assert_eq!(read_snapshot(41,17,true,true).err(),Some(Outcome::Unavailable)));
 }
 #[test]fn each_attempt_builds_parts_from_scratch(){
  let mut first=data();first.formats.insert(id("HTML Format"),Err(Outcome::Unavailable));
  run(first,||assert_eq!(read_snapshot(41,17,true,false).err(),Some(Outcome::Unavailable)));
  let mut second=data();second.seq=18;second.formats.insert(13,Ok(text("synthetic-next")));second.formats.insert(id("HTML Format"),Ok(b"<b>next</b>\0".to_vec()));
  run(second,||{
   let clip=read_snapshot(41,18,true,false).unwrap();
   assert_eq!(clip.parts,vec![Part::new("unicode",text_bytes("synthetic-next")),Part::new("html",b"<b>next</b>".to_vec())]);
   assert_eq!(diagnostics::omitted(),0);
  });
 }
}

#[cfg(test)]mod format_tests{
 use super::*;
 #[test]fn only_unavailable_formats_can_be_omitted_on_last_attempt(){
  diagnostics::clear_reason();
  assert_eq!(optional_format(Err(Outcome::Unavailable),false,2),Err(Outcome::Unavailable));
  assert_eq!(optional_format(Err(Outcome::Unavailable),true,2),Ok(None));assert_eq!(diagnostics::omitted(),2);
  for terminal in [Outcome::PrivateMarker,Outcome::OwnerExcluded,Outcome::Changed,Outcome::TooLarge,Outcome::Unsupported]{
   assert_eq!(optional_format(Err(terminal),true,4),Err(terminal));
  }
  assert_eq!(optional_format(Ok(vec![65,0]),true,1),Ok(Some(vec![65,0])));
  diagnostics::clear_reason();assert_eq!(diagnostics::omitted(),0);
 }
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
