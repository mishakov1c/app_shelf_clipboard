//! Lab-only clipboard restoration; no global keyboard injection.
use super::{Hwnd,Part,registered,sequence,owner_pid,read_raw,ClipboardGuard,OpenClipboard,GlobalLock,GlobalUnlock,GetWindowThreadProcessId};
use std::ptr::null_mut;
#[link(name="user32")]extern "system"{
 fn EmptyClipboard()->i32;fn SetClipboardData(f:u32,h:Hwnd)->Hwnd;
 fn GetForegroundWindow()->Hwnd;fn SetForegroundWindow(h:Hwnd)->i32;
 fn GetAncestor(h:Hwnd,flags:u32)->Hwnd;fn GetClassNameW(h:Hwnd,b:*mut u16,n:i32)->i32;
 fn GetGUIThreadInfo(tid:u32,info:*mut GuiInfo)->i32;
 fn SendMessageTimeoutW(h:Hwnd,m:u32,w:usize,l:isize,flags:u32,timeout:u32,result:*mut usize)->isize;
}
#[link(name="kernel32")]extern "system"{
 fn GlobalAlloc(flags:u32,n:usize)->Hwnd;fn GlobalFree(h:Hwnd)->Hwnd;
}
#[repr(C)]struct Rect{left:i32,top:i32,right:i32,bottom:i32}
#[repr(C)]struct GuiInfo{size:u32,flags:u32,active:Hwnd,focus:Hwnd,capture:Hwnd,menu:Hwnd,move_size:Hwnd,caret:Hwnd,rect:Rect}
struct Memory(Hwnd);
impl Drop for Memory{fn drop(&mut self){if !self.0.is_null(){unsafe{GlobalFree(self.0);}}}}
fn file_blob(data:&[u8])->Option<Vec<u8>>{
 let names:Vec<String>=serde_json::from_slice(data).ok()?;if names.is_empty()||names.len()>1024{return None;}
 let mut out=vec![0;20];out[0]=20;out[16]=1;
 for name in names{if name.is_empty()||name.contains('\0')||name.encode_utf16().count()>32767{return None;}
  for c in name.encode_utf16().chain(Some(0)){out.extend_from_slice(&c.to_le_bytes());if out.len()>super::FORMAT_BUDGET{return None;}}
 }out.extend_from_slice(&[0,0]);Some(out)
}
fn formats(parts:&[Part],plain:bool)->Option<Vec<(u32,Vec<u8>)>>{
 let mut out=Vec::new();
 for part in parts{
  if plain&&part.format!="unicode"{continue;}
  let (id,data)=match part.format.as_str(){
   "unicode"=>{let mut b=part.data.clone();if b.len()%2!=0||b.chunks_exact(2).any(|v|v==[0,0]){return None;}b.extend_from_slice(&[0,0]);(13,b)},
   "html"|"rtf"=>{if part.data.contains(&0){return None;}let mut b=part.data.clone();b.push(0);(registered(if part.format=="html"{"HTML Format"}else{"Rich Text Format"})?,b)},
   "png"=>(registered("PNG")?,part.data.clone()),"dib"=>(8,part.data.clone()),"dibv5"=>(17,part.data.clone()),
   "files"=>(15,file_blob(&part.data)?),_=>return None,
  };
  if data.is_empty(){return None;}out.push((id,data));
 }
 if out.is_empty(){return None;}
 // Mark every restored snapshot so monitors that honor privacy markers ignore it.
 out.insert(0,(registered("ExcludeClipboardContentFromMonitorProcessing")?,vec![1,0,0,0]));
 out.insert(1,(registered("CanIncludeInClipboardHistory")?,vec![0;4]));
 out.insert(2,(registered("CanUploadToCloudClipboard")?,vec![0;4]));
 Some(out)
}
fn test_owner()->Option<u32>{super::test_owner()}
fn pid(h:Hwnd)->u32{unsafe{let mut p=0;GetWindowThreadProcessId(h,&mut p);p}}
fn eligible_owner(writer:u32)->bool{let p=owner_pid();if super::CANDIDATE&&!super::lab_allowed(){true}else{p==writer||p==std::process::id()}}
pub fn restore(parts:&[Part],plain:bool,window:usize)->Result<u32,String>{
 let writer=if super::CANDIDATE&&!super::lab_allowed(){0}else{test_owner().ok_or("Test clipboard unavailable")?};let h=window as Hwnd;
 if h.is_null()||pid(h)!=std::process::id()||!eligible_owner(writer){return Err("Clipboard owner changed".into());}
 let baseline=sequence();
 let values=formats(parts,plain).ok_or("Unsupported restore format")?;
 // Allocate all handles before touching clipboard. Ownership transfers only on success.
 let mut mem=Vec::new();
 unsafe{
  for (f,b) in values{
   let handle=Memory(GlobalAlloc(0x42,b.len()));if handle.0.is_null(){return Err("Clipboard allocation failed".into());}
   let p=GlobalLock(handle.0);if p.is_null(){return Err("Clipboard lock failed".into());}
   std::ptr::copy_nonoverlapping(b.as_ptr(),p as *mut u8,b.len());GlobalUnlock(handle.0);mem.push((f,handle));
  }
  if OpenClipboard(h)==0{return Err("Clipboard busy".into());}
  let _guard=ClipboardGuard;
  if sequence()!=baseline||!eligible_owner(writer){return Err("Clipboard changed".into());}
  if EmptyClipboard()==0{return Err("Clipboard clear failed".into());}
  for (f,handle) in &mut mem{
   if SetClipboardData(*f,handle.0).is_null(){EmptyClipboard();return Err("Clipboard write failed (partial contents removed)".into());}
   handle.0=null_mut();
  }
 }
 Ok(sequence())
}
pub fn ui_copy(parts:&[Part],plain:bool)->Result<(),String>{
 let h=unsafe{GetForegroundWindow()};
 restore(parts,plain,h as usize).map(|_|())
}
// Only the explicit hosted test writer's currently focused standard EDIT control.
// No arbitrary application activation or global input injection.
fn edit_class(class:&str)->bool{
 class.eq_ignore_ascii_case("Edit")||class.get(.."WindowsForms10.Edit.".len()).is_some_and(|prefix|prefix.eq_ignore_ascii_case("WindowsForms10.Edit."))
}
fn validate_target(target:usize,writer:u32)->Result<(),String>{unsafe{
 let h=target as Hwnd;let mut p=0;let tid=GetWindowThreadProcessId(h,&mut p);
 if h.is_null()||p!=writer||tid==0{return Err("Paste target owner or handle changed".into());}
 let root=GetAncestor(h,2);let foreground=GetForegroundWindow();
 if root.is_null()||root!=foreground{return Err("Paste target not foreground".into());}
 let mut info:GuiInfo=std::mem::zeroed();info.size=std::mem::size_of::<GuiInfo>() as u32;
 if GetGUIThreadInfo(tid,&mut info)==0{return Err("Paste target GUI thread unavailable".into());}
 if info.focus!=h{return Err("Paste target not focused".into());}
 let mut class=[0u16;256];let n=GetClassNameW(h,class.as_mut_ptr(),class.len() as i32);
 if n<=0{return Err("Paste target class unavailable".into());}
 let class=String::from_utf16_lossy(&class[..n as usize]);
 if !edit_class(&class){return Err("Paste target class not allowed".into());}
 Ok(())
}}
#[derive(Clone,Copy,Debug,serde::Serialize,serde::Deserialize)]
pub struct PasteTarget{root:usize,field:usize,thread:u32,writer:u32,seq:u32,at:i64}
pub fn snapshot_target()->Option<PasteTarget>{unsafe{
 if super::CANDIDATE{return None;}let writer=test_owner()?;let root=GetForegroundWindow();let mut owner=0;let tid=GetWindowThreadProcessId(root,&mut owner);
 if root.is_null()||owner!=writer||tid==0{return None;}
 let mut info:GuiInfo=std::mem::zeroed();info.size=std::mem::size_of::<GuiInfo>() as u32;
 if GetGUIThreadInfo(tid,&mut info)==0{return None;}
 let field=info.focus as usize;validate_target(field,writer).ok()?;
 Some(PasteTarget{root:root as usize,field,thread:tid,writer,seq:sequence(),at:super::storage::now_ms()})
}}
fn snapshot_valid(t:&PasteTarget)->bool{unsafe{
 let mut p=0;let tid=GetWindowThreadProcessId(t.field as Hwnd,&mut p);
 test_owner()==Some(t.writer)&&p==t.writer&&tid!=0&&tid==t.thread&&
 GetAncestor(t.field as Hwnd,2) as usize==t.root&&pid(t.root as Hwnd)==t.writer&&
 (0..=60_000).contains(&super::storage::now_ms().saturating_sub(t.at))&&sequence()==t.seq&&eligible_owner(t.writer)
}}
pub fn quick_paste(parts:&[Part],plain:bool,target:PasteTarget)->Result<(),String>{
 let quick=unsafe{GetForegroundWindow()};
 if quick.is_null()||pid(quick)!=std::process::id()||!snapshot_valid(&target){return Err("Original test target or clipboard changed".into());}
 // Validate the exact saved target before any focus change. No substitute target.
 if formats(parts,plain).is_none(){return Err("Unsupported restore format".into());}
 if unsafe{SetForegroundWindow(target.root as Hwnd)}==0{return Err("Cannot restore original test window".into());}
 let deadline=std::time::Instant::now()+std::time::Duration::from_millis(500);
 loop{
  if !snapshot_valid(&target){return Err("Original test target or clipboard changed".into());}
  if validate_target(target.field,target.writer).is_ok(){break;}
  if std::time::Instant::now()>=deadline{return Err("Original test field not focused".into());}
  std::thread::sleep(std::time::Duration::from_millis(15));
 }
 paste_test(parts,plain,quick as usize,target.field)
}
pub fn paste_test(parts:&[Part],plain:bool,window:usize,target:usize)->Result<(),String>{
 let writer=test_owner().ok_or("Test paste unavailable")?;
 validate_target(target,writer)?;
 let seq=restore(parts,plain,window)?;
 validate_target(target,writer)?;
 if sequence()!=seq||owner_pid()!=std::process::id(){return Err("Paste clipboard changed".into());}
 let mut result=0usize;
 if unsafe{SendMessageTimeoutW(target as Hwnd,0x0302,0,0,3,1500,&mut result)}==0{return Err("Test paste failed".into());}
 Ok(())
}
pub fn verify(parts:&[Part],plain:bool,window:usize)->Result<(),String>{
 if test_owner().is_none()||owner_pid()!=std::process::id(){return Err("Unexpected clipboard owner".into());}
 if unsafe{OpenClipboard(window as Hwnd)}==0{return Err("Clipboard busy".into());}let _guard=ClipboardGuard;
 if owner_pid()!=std::process::id(){return Err("Unexpected clipboard owner".into());}
 let expected=formats(parts,plain).ok_or("Invalid expected format")?;
 for (f,b) in expected{
  let raw=read_raw(f,super::FORMAT_BUDGET).map_err(|_|"Missing restored format")?;
  if !super::exact_fixture(&raw,&b){return Err("Restored bytes mismatch".into());}
 }
 if plain{for name in ["HTML Format","Rich Text Format","PNG"]{if super::available(registered(name).ok_or("Registration")?){return Err("Unexpected rich format".into());}}if super::available(15){return Err("Unexpected files".into());}}
 Ok(())
}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn edit_class_case_insensitive(){
  for name in ["Edit","EDIT","WindowsForms10.Edit.app.0.188b818_r3_ad1","WindowsForms10.EDIT.app.0.123"]{assert!(edit_class(name));}
  for name in ["","RichEdit","WindowsForms10.Button.app.0.123","WindowsForms10.EditFake.app.0.123","WindowsForms10.Edit","WindowsForms10.Édit.app.0.123"]{assert!(!edit_class(name));}
 }
 #[test]fn file_drop_round_trip(){
  let p=super::super::file_part(1);let data=file_blob(&p.data).unwrap();assert_eq!(super::super::parse_drop(&data,1024).unwrap(),p.data);
  assert!(file_blob(br#"["a\u0000b"]"#).is_none());assert!(file_blob(b"[]").is_none());
 }
}
