//! Explicit clipboard restoration and one-shot original-window paste.
use super::{Hwnd,Part,registered,sequence,owner_pid,read_raw,ClipboardGuard,OpenClipboard,GlobalLock,GlobalUnlock,GetWindowThreadProcessId};
use std::ptr::null_mut;
#[link(name="user32")]extern "system"{
 fn EmptyClipboard()->i32;fn SetClipboardData(f:u32,h:Hwnd)->Hwnd;
 fn GetForegroundWindow()->Hwnd;fn SetForegroundWindow(h:Hwnd)->i32;
 fn GetAncestor(h:Hwnd,flags:u32)->Hwnd;fn GetClassNameW(h:Hwnd,b:*mut u16,n:i32)->i32;
 fn GetGUIThreadInfo(tid:u32,info:*mut GuiInfo)->i32;
 fn GetAsyncKeyState(key:i32)->i16;
 fn SendInput(count:u32,input:*const Input,size:i32)->u32;
 fn IsWindow(h:Hwnd)->i32;
 fn SendMessageTimeoutW(h:Hwnd,m:u32,w:usize,l:isize,flags:u32,timeout:u32,result:*mut usize)->isize;
}
#[link(name="kernel32")]extern "system"{
 fn GlobalAlloc(flags:u32,n:usize)->Hwnd;fn GlobalFree(h:Hwnd)->Hwnd;
 fn OpenProcess(access:u32,inherit:i32,pid:u32)->Hwnd;
 fn GetProcessTimes(h:Hwnd,creation:*mut u64,exit:*mut u64,kernel:*mut u64,user:*mut u64)->i32;
 fn CloseHandle(h:Hwnd)->i32;
}
#[repr(C)]struct Rect{left:i32,top:i32,right:i32,bottom:i32}
#[repr(C)]struct GuiInfo{size:u32,flags:u32,active:Hwnd,focus:Hwnd,capture:Hwnd,menu:Hwnd,move_size:Hwnd,caret:Hwnd,rect:Rect}
// INPUT includes the full native union, not just KEYBDINPUT.
#[repr(C)]#[derive(Clone,Copy)]struct KeyInput{vk:u16,scan:u16,flags:u32,time:u32,extra:usize}
#[repr(C)]#[derive(Clone,Copy)]struct MouseInput{x:i32,y:i32,data:u32,flags:u32,time:u32,extra:usize}
#[repr(C)]union InputData{key:KeyInput,mouse:MouseInput}
#[repr(C)]struct Input{kind:u32,data:InputData}
fn key_input(vk:u16,up:bool)->Input{Input{kind:1,data:InputData{key:KeyInput{vk,scan:0,flags:if up{2}else{0},time:0,extra:0}}}}
fn modifiers_up()->bool{[0x10,0x11,0x12,0x5b,0x5c,0x0d,0x56].iter().all(|&k|(unsafe{GetAsyncKeyState(k)})>=0)}
fn process_birth(pid:u32)->Option<u64>{unsafe{
 let h=OpenProcess(0x1000,0,pid);if h.is_null(){return None;}
 let (mut created,mut exit,mut kernel,mut user)=(0u64,0u64,0u64,0u64);
 let ok=GetProcessTimes(h,&mut created,&mut exit,&mut kernel,&mut user);CloseHandle(h);
 (ok!=0).then_some(created)
}}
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
 if !plain&&!parts.iter().any(|p|p.format=="dibv5"){
  if let Some(png)=parts.iter().find(|p|p.format=="png"){
   // PNG alone does not advertise CF_DIB to all Windows consumers.
   // Windows synthesizes CF_DIB/CF_BITMAP from this standard DIBV5 representation.
   // Generate before opening/emptying the clipboard; keep the original PNG unchanged.
   out.push((17,super::preview::png_dibv5(&png.data)?));
  }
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
pub struct PasteTarget{root:usize,field:usize,thread:u32,writer:u32,seq:u32,at:i64,birth:u64}
pub fn snapshot_target()->Option<PasteTarget>{unsafe{
 let root=GetForegroundWindow();let mut owner=0;let tid=GetWindowThreadProcessId(root,&mut owner);
 if root.is_null()||owner==0||tid==0{return None;}
 if !super::CANDIDATE||super::lab_allowed(){if test_owner()!=Some(owner){return None;}}
 if super::CANDIDATE{
  let name=super::privacy::executable(owner)?;
  if matches!(name.as_str(),"clipboard_integrated_ui.exe"|"clipboard_integrated_host.exe"){return None;}
 }
 let mut info:GuiInfo=std::mem::zeroed();info.size=std::mem::size_of::<GuiInfo>() as u32;
 if GetGUIThreadInfo(tid,&mut info)==0||info.focus.is_null()||info.active!=root||info.flags&0x1e!=0{return None;}
 let field=info.focus as usize;
 if !super::CANDIDATE{validate_target(field,owner).ok()?;}
 let target=PasteTarget{root:root as usize,field,thread:tid,writer:owner,seq:sequence(),at:super::storage::now_ms(),birth:process_birth(owner)?};
 identity_valid(&target).then_some(target)
}}
fn identity_valid(t:&PasteTarget)->bool{unsafe{
 let mut p=0;let tid=GetWindowThreadProcessId(t.field as Hwnd,&mut p);
 let root=t.root as Hwnd;let field=t.field as Hwnd;
 (super::CANDIDATE&&!super::lab_allowed()||test_owner()==Some(t.writer))&&
 IsWindow(root)!=0&&IsWindow(field)!=0&&p==t.writer&&tid!=0&&tid==t.thread&&
 GetAncestor(field,2)==root&&pid(root)==t.writer&&
 process_birth(t.writer)==Some(t.birth)&&
 (0..=60_000).contains(&super::storage::now_ms().saturating_sub(t.at))
}}
fn snapshot_valid(t:&PasteTarget)->bool{
 identity_valid(t)&&sequence()==t.seq&&eligible_owner(t.writer)
}
fn focused_target(t:&PasteTarget)->bool{unsafe{
 if GetForegroundWindow() as usize!=t.root||!identity_valid(t){return false;}
 let mut info:GuiInfo=std::mem::zeroed();info.size=std::mem::size_of::<GuiInfo>() as u32;
 GetGUIThreadInfo(t.thread,&mut info)!=0&&info.active as usize==t.root&&info.focus as usize==t.field&&info.flags&0x1e==0
}}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]pub enum PasteResult{Sent,Copied}
/// Only explicit user selection in our foreground quick window invokes paste.
/// Never substitute a different target. Failed activation/dispatch is copy-only.
/// SendInput targets foreground, so Windows cannot offer atomic focus+input.
pub fn paste_candidate(parts:&[Part],plain:bool,target:Option<PasteTarget>)->Result<PasteResult,String>{
 if !super::CANDIDATE{return Err("Production paste unavailable".into());}
 let quick=unsafe{GetForegroundWindow()};
 if quick.is_null()||pid(quick)!=std::process::id(){return Err("Quick window not foreground".into());}
 let safe=target.filter(snapshot_valid);
 let seq=restore(parts,plain,quick as usize)?;
 let Some(target)=safe else{return Ok(PasteResult::Copied);};
 let until=std::time::Instant::now()+std::time::Duration::from_millis(400);
 while !modifiers_up(){
  if unsafe{GetForegroundWindow()}!=quick||std::time::Instant::now()>=until{return Ok(PasteResult::Copied);}
  std::thread::sleep(std::time::Duration::from_millis(10));
 }
 if unsafe{GetForegroundWindow()}!=quick||sequence()!=seq||owner_pid()!=std::process::id()||!identity_valid(&target){return Ok(PasteResult::Copied);}
 if unsafe{SetForegroundWindow(target.root as Hwnd)}==0{return Ok(PasteResult::Copied);}
 let until=std::time::Instant::now()+std::time::Duration::from_millis(500);
 loop{
  let foreground=unsafe{GetForegroundWindow()};
  if (foreground!=quick&&foreground as usize!=target.root)||!identity_valid(&target)||sequence()!=seq||owner_pid()!=std::process::id(){return Ok(PasteResult::Copied);}
  if focused_target(&target){break;}
  if std::time::Instant::now()>=until{return Ok(PasteResult::Copied);}
  std::thread::sleep(std::time::Duration::from_millis(10));
 }
 // No forced focus, AttachThreadInput, elevation or UIPI bypass.
 if !modifiers_up()||!focused_target(&target)||sequence()!=seq||owner_pid()!=std::process::id(){return Ok(PasteResult::Copied);}
 let inputs=[key_input(0x11,false),key_input(0x56,false),key_input(0x56,true),key_input(0x11,true)];
 let sent=unsafe{SendInput(inputs.len() as u32,inputs.as_ptr(),std::mem::size_of::<Input>() as i32)};
 // Do not retry automatically; partial delivery may have already pasted.
 if sent==4{Ok(PasteResult::Sent)}else{
  if sent>0{
   let releases=[key_input(0x56,true),key_input(0x11,true)];
   unsafe{SendInput(2,releases.as_ptr(),std::mem::size_of::<Input>() as i32);}
  }
  Ok(PasteResult::Copied)
 }
}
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
 #[test]
 #[ignore="Requires private window-station access; never fall back to the user's clipboard"]
 fn image_formats_round_trip_on_private_window_station(){
  const FLAG:&str="APPSHELF_TEST_PRIVATE_IMAGE_STATION";
  if std::env::var_os(FLAG).is_none(){
   let output=std::process::Command::new(std::env::current_exe().unwrap())
    .args(["--exact","restore::tests::image_formats_round_trip_on_private_window_station","--ignored","--nocapture","--test-threads=1"])
    .env(FLAG,"1").output().unwrap();
   assert!(output.status.success(),"private-station probe failed: {}\n{}",String::from_utf8_lossy(&output.stdout),String::from_utf8_lossy(&output.stderr));
   println!("{}",String::from_utf8_lossy(&output.stdout));return;
  }
  // A subprocess with its own non-interactive window station and desktop.
  // It cannot see, replace, back up or restore the user's real clipboard.
  #[link(name="user32")]extern "system"{
   fn CreateWindowStationW(name:*const u16,flags:u32,access:u32,security:*const std::ffi::c_void)->Hwnd;
   fn SetProcessWindowStation(station:Hwnd)->i32;
   fn CreateDesktopW(name:*const u16,device:*const u16,mode:*const std::ffi::c_void,flags:u32,access:u32,security:*const std::ffi::c_void)->Hwnd;
   fn SetThreadDesktop(desktop:Hwnd)->i32;
   fn CreateWindowExW(ex:u32,class:*const u16,title:*const u16,style:u32,x:i32,y:i32,w:i32,h:i32,parent:Hwnd,menu:Hwnd,instance:Hwnd,param:*mut std::ffi::c_void)->Hwnd;
  }
  fn wide(s:&str)->Vec<u16>{s.encode_utf16().chain(Some(0)).collect()}
  unsafe{
   let station=CreateWindowStationW(wide(&format!("AppShelfImageProbe{}",std::process::id())).as_ptr(),0,0x000f037f,std::ptr::null());
   assert!(!station.is_null(),"CreateWindowStation failed: {}",std::io::Error::last_os_error());
   assert_ne!(SetProcessWindowStation(station),0,"private station required");
   let desktop=CreateDesktopW(wide("ImageProbe").as_ptr(),std::ptr::null(),std::ptr::null(),0,0x10000000,std::ptr::null());
   assert!(!desktop.is_null());assert_ne!(SetThreadDesktop(desktop),0);
   let h=CreateWindowExW(0,wide("STATIC").as_ptr(),wide("SyntheticImageProbe").as_ptr(),0,0,0,10,10,null_mut(),null_mut(),null_mut(),null_mut());
   assert!(!h.is_null());
   let png_id=registered("PNG").unwrap();
   let rgba=[240,17,99,0,13,222,45,128,90,60,240,255,9,8,7,1,111,5,88,254,4,170,40,64];
   let png=synthetic_png(3,2,&rgba);let dib=super::super::preview::png_dibv5(&png).unwrap();
   fn publish(h:Hwnd,values:&[(u32,Vec<u8>)]){unsafe{
    assert_ne!(OpenClipboard(h),0);let _guard=ClipboardGuard;assert_ne!(EmptyClipboard(),0);
    for (id,data) in values{
     let mut mem=Memory(GlobalAlloc(0x42,data.len()));assert!(!mem.0.is_null());
     let p=GlobalLock(mem.0);assert!(!p.is_null());std::ptr::copy_nonoverlapping(data.as_ptr(),p as *mut u8,data.len());GlobalUnlock(mem.0);
     assert!(!SetClipboardData(*id,mem.0).is_null());mem.0=null_mut();
    }
   }}
   publish(h,&[(png_id,png.clone()),(17,dib)]);
   assert!(super::super::available(8));assert!(super::super::available(17));
   let seq=sequence();
   assert_ne!(OpenClipboard(h),0);
   let clip={let _guard=ClipboardGuard;super::super::read_snapshot(std::process::id(),seq,true,false).unwrap()};
   assert_eq!(clip.parts,vec![Part::new("png",png.clone())],"compact capture stores PNG only");
   // Reproduce the previous writer: PNG alone cannot synthesize standard Windows bitmaps.
   publish(h,&[(png_id,png.clone())]);
   assert!(!super::super::available(8));assert!(!super::super::available(17));
   publish(h,&formats(&clip.parts,false).unwrap());
   assert!(super::super::available(8),"CF_DIB must be advertised to generic Windows consumers");
   assert!(super::super::available(17));
   assert_ne!(OpenClipboard(h),0);let _guard=ClipboardGuard;
   assert!(super::super::exact_fixture(&read_raw(png_id,1024*1024).unwrap(),&png));
   let native=read_raw(17,1024*1024).unwrap();
   assert_eq!(super::super::preview::dib_rgba(&native),Some((3,2,rgba.to_vec())));
   let legacy=read_raw(8,1024*1024).unwrap();
   let (w,height,_)=super::super::preview::dib_rgba(&legacy).unwrap();assert_eq!((w,height),(3,2));
   println!("PASS isolated clipboard: original PNG+DIBV5 -> stored PNG -> old PNG-only lacks DIB -> restored PNG+DIBV5 advertises DIB; PNG bytes/RGBA/dimensions unchanged");
  }
 }
 fn synthetic_png(w:u32,h:u32,rgba:&[u8])->Vec<u8>{
  let mut out=Vec::new();{
   let mut e=png::Encoder::new(&mut out,w,h);e.set_color(png::ColorType::Rgba);e.set_depth(png::BitDepth::Eight);
   let mut writer=e.write_header().unwrap();writer.write_image_data(rgba).unwrap();writer.finish().unwrap();
  }out
 }
 #[test]fn png_restore_adds_dibv5_without_changing_source_or_alpha(){
  let rgba=vec![240,17,99,0,13,222,45,128,90,60,240,255,9,8,7,1,111,5,88,254,4,170,40,64];
  let png=synthetic_png(3,2,&rgba);let parts=vec![Part::new("png",png.clone())];
  let before=super::super::storage::encode(&super::super::storage::Snapshot{source:"synthetic.exe".into(),parts:parts.clone()}).unwrap();
  let values=formats(&parts,false).unwrap();
  let png_id=registered("PNG").unwrap();
  assert_eq!(values.iter().find(|(id,_)|*id==png_id).unwrap().1,png);
  let dib=&values.iter().find(|(id,_)|*id==17).unwrap().1;
  assert_eq!(super::super::preview::dib_rgba(dib),Some((3,2,rgba)));
  assert!(values.iter().position(|(id,_)|*id==png_id)<values.iter().position(|(id,_)|*id==17));
  assert_eq!(super::super::storage::encode(&super::super::storage::Snapshot{source:"synthetic.exe".into(),parts}).unwrap(),before);
 }
 #[test]fn image_fallback_does_not_duplicate_native_formats_or_affect_plain_copy(){
  let png=synthetic_png(1,1,&[10,20,30,128]);let dib=super::super::preview::png_dibv5(&png).unwrap();
  let parts=vec![Part::new("png",png),Part::new("dibv5",dib.clone()),Part::new("unicode",vec![65,0])];
  let rich=formats(&parts,false).unwrap();assert_eq!(rich.iter().filter(|(id,_)|*id==17).count(),1);
  assert_eq!(rich.iter().find(|(id,_)|*id==17).unwrap().1,dib);
  let plain=formats(&parts,true).unwrap();assert_eq!(plain.len(),4);assert_eq!(plain.last().unwrap().0,13);
  assert!(formats(&[Part::new("png",b"invalid".to_vec())],false).is_none());
 }
 #[test]fn native_input_layout(){assert_eq!(std::mem::size_of::<Input>(),if usize::BITS==64{40}else{28});assert_eq!(std::mem::align_of::<Input>(),std::mem::align_of::<usize>());}
 #[test]fn edit_class_case_insensitive(){
  for name in ["Edit","EDIT","WindowsForms10.Edit.app.0.188b818_r3_ad1","WindowsForms10.EDIT.app.0.123"]{assert!(edit_class(name));}
  for name in ["","RichEdit","WindowsForms10.Button.app.0.123","WindowsForms10.EditFake.app.0.123","WindowsForms10.Edit","WindowsForms10.Édit.app.0.123"]{assert!(!edit_class(name));}
 }
 #[test]fn file_drop_round_trip(){
  let p=super::super::file_part(1);let data=file_blob(&p.data).unwrap();assert_eq!(super::super::parse_drop(&data,1024).unwrap(),p.data);
  assert!(file_blob(br#"["a\u0000b"]"#).is_none());assert!(file_blob(b"[]").is_none());
 }
}
