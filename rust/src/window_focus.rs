//! Explicit user-invoked activation only: no TopMost, input injection or focus polling.
use std::{ffi::c_void,ptr::null_mut,time::{Duration,Instant}};
type Hwnd=*mut c_void;
#[link(name="user32")]extern "system"{
 fn GetForegroundWindow()->Hwnd;
 fn GetWindowThreadProcessId(h:Hwnd,p:*mut u32)->u32;
 fn EnumWindows(f:extern "system" fn(Hwnd,isize)->i32,l:isize)->i32;
 fn GetWindowTextW(h:Hwnd,text:*mut u16,count:i32)->i32;
 fn IsWindow(h:Hwnd)->i32;
 fn IsWindowVisible(h:Hwnd)->i32;
 fn IsIconic(h:Hwnd)->i32;
 fn ShowWindowAsync(h:Hwnd,n:i32)->i32;
 fn SetForegroundWindow(h:Hwnd)->i32;
 fn AllowSetForegroundWindow(pid:u32)->i32;
 fn SetWindowLongPtrW(h:Hwnd,index:i32,value:isize)->isize;
 fn SetPropW(h:Hwnd,name:*const u16,value:Hwnd)->i32;
 fn GetPropW(h:Hwnd,name:*const u16)->Hwnd;
}
const TARGET:&str="AppShelf.Clipboard.ReturnWindow";
const TARGET_PID:&str="AppShelf.Clipboard.ReturnPid";
fn wide(s:&str)->Vec<u16>{s.encode_utf16().chain(Some(0)).collect()}
fn pid(h:Hwnd)->u32{let mut p=0;unsafe{GetWindowThreadProcessId(h,&mut p);}p}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub struct Origin{pub window:usize,pub process:u32}
pub fn foreground()->Origin{unsafe{let h=GetForegroundWindow();Origin{window:h as usize,process:pid(h)}}}
pub fn grant(process:u32){if process!=0{unsafe{AllowSetForegroundWindow(process);}}}
pub fn grant_host(){if let Ok(p)=std::env::var("APPSHELF_UI_HOST_PID").unwrap_or_default().parse(){grant(p);}}
struct Search<'a>{process:u32,prefix:&'a str,window:Hwnd}
extern "system" fn find(h:Hwnd,l:isize)->i32{unsafe{
 let s=&mut *(l as *mut Search<'_>);
 if pid(h)!=s.process{return 1;}
 let mut text=[0;512];let n=GetWindowTextW(h,text.as_mut_ptr(),512);
 if n>0&&String::from_utf16_lossy(&text[..n as usize]).starts_with(s.prefix){s.window=h;0}else{1}
}}
fn locate(process:u32,prefix:&str)->Hwnd{
 let mut s=Search{process,prefix,window:null_mut()};unsafe{EnumWindows(find,&mut s as *mut _ as isize);}s.window
}
fn remember(origin:Origin,process:u32)->bool{origin.window!=0&&origin.process!=0&&origin.process!=process}
fn can_return(origin:Origin,current:u32,ours:u32,live_pid:u32)->bool{
 remember(origin,ours)&&current==ours&&origin.process==live_pid
}
#[derive(Debug,PartialEq,Eq)]enum Step{Restore,Activate,Done}
fn step(visible:bool,minimized:bool,foreground:bool)->Step{
 if minimized||!visible{Step::Restore}else if foreground{Step::Done}else{Step::Activate}
}
pub fn activate(process:u32,prefix:&str,origin:Origin,owned:bool)->Result<(),String>{
 activate_exact(process,prefix,origin,owned,0)
}
fn activate_exact(process:u32,prefix:&str,origin:Origin,owned:bool,exact:usize)->Result<(),String>{unsafe{
 let until=Instant::now()+Duration::from_millis(1800);
 let mut configured=null_mut();
 loop{
  let h=if exact==0{locate(process,prefix)}else{exact as Hwnd};
  if !h.is_null()&&(IsWindow(h)==0||pid(h)!=process){return Err("UI window closed".into());}
  if !h.is_null(){
   if configured!=h{
    if remember(origin,process)&&IsWindow(origin.window as Hwnd)!=0&&pid(origin.window as Hwnd)==origin.process{
     if SetPropW(h,wide(TARGET).as_ptr(),origin.window as Hwnd)==0||
      SetPropW(h,wide(TARGET_PID).as_ptr(),origin.process as usize as Hwnd)==0{return Err("UI return target".into());}
     if owned{SetWindowLongPtrW(h,-8,origin.window as isize);}
    }
    configured=h;
   }
   match step(IsWindowVisible(h)!=0,IsIconic(h)!=0,GetForegroundWindow()==h){
    Step::Restore=>{ShowWindowAsync(h,9);}
    Step::Done=>return Ok(()),
    Step::Activate=>{
     SetForegroundWindow(h);
     // API success alone is not evidence that Windows granted foreground activation.
     if GetForegroundWindow()==h{return Ok(());}
    }
   }
  }
  if Instant::now()>=until{return Err("UI foreground activation timeout".into());}
  std::thread::sleep(Duration::from_millis(25));
 }
}}
pub fn return_to_origin(){unsafe{
 let ours=std::process::id();let h=GetForegroundWindow();if h.is_null()||pid(h)!=ours{return;}
 let origin=Origin{window:GetPropW(h,wide(TARGET).as_ptr()) as usize,process:GetPropW(h,wide(TARGET_PID).as_ptr()) as usize as u32};
 if can_return(origin,foreground().process,ours,pid(origin.window as Hwnd))&&IsWindow(origin.window as Hwnd)!=0{
  // Never steal focus back after the user has switched to another application.
  let _=activate_exact(origin.process,"",Origin::default(),false,origin.window);
 }
}}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn minimized_and_hidden_windows_restore_before_activation(){
  assert_eq!(step(true,true,false),Step::Restore);
  assert_eq!(step(false,false,false),Step::Restore);
  assert_eq!(step(true,false,false),Step::Activate);
  assert_eq!(step(true,false,true),Step::Done);
 }
 #[test]fn visible_window_or_successful_api_call_does_not_prove_focus(){
  for _ in 0..20{assert_eq!(step(true,false,false),Step::Activate);}
  assert_eq!(step(true,false,true),Step::Done);
 }
 #[test]fn repeated_activation_keeps_origin_and_rejects_self(){
  let o=Origin{window:42,process:10};
  for _ in 0..20{assert!(remember(o,20));assert!(can_return(o,20,20,10));}
  assert!(!remember(Origin{window:43,process:20},20));
  assert!(!remember(Origin::default(),20));
 }
 #[test]fn close_does_not_steal_focus_or_activate_reused_window(){
  let o=Origin{window:42,process:10};
  assert!(!can_return(o,30,20,10));assert!(!can_return(o,20,20,99));
 }
}
