//! Explicit user-invoked activation only; no cross-process ownership, TopMost or injected input.
use std::{ffi::c_void,ptr::null_mut,sync::atomic::{AtomicBool,Ordering},time::{Duration,Instant}};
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
 fn FlashWindowEx(info:*mut FlashInfo)->i32;
 fn RemovePropW(h:Hwnd,name:*const u16)->Hwnd;
 fn SetPropW(h:Hwnd,name:*const u16,value:Hwnd)->i32;
 fn GetPropW(h:Hwnd,name:*const u16)->Hwnd;
}
#[repr(C)]
struct FlashInfo{size:u32,window:Hwnd,flags:u32,count:u32,timeout:u32}
const TARGET:&str="AppShelf.Clipboard.ReturnWindow";
const TARGET_PID:&str="AppShelf.Clipboard.ReturnPid";
fn wide(s:&str)->Vec<u16>{s.encode_utf16().chain(Some(0)).collect()}
fn pid(h:Hwnd)->u32{let mut p=0;unsafe{GetWindowThreadProcessId(h,&mut p);}p}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub struct Origin{pub window:usize,pub process:u32}
pub fn foreground()->Origin{unsafe{let h=GetForegroundWindow();Origin{window:h as usize,process:pid(h)}}}
// The caller grants the process that actually invokes SetForegroundWindow.
pub fn grant_host(){
 if let Ok(p)=std::env::var("APPSHELF_UI_HOST_PID").unwrap_or_default().parse::<u32>(){
  if p!=0{unsafe{AllowSetForegroundWindow(p);}}
 }
}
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
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Activation{Foreground,Visible}
fn may_activate(origin:Origin,current:Origin)->bool{
 current.window==0||current==origin
}
fn visible_result(visible:bool,minimized:bool,foreground:bool)->Option<Activation>{
 if !visible||minimized{None}else if foreground{Some(Activation::Foreground)}else{Some(Activation::Visible)}
}
fn flash(h:Hwnd){unsafe{
 let mut info=FlashInfo{size:std::mem::size_of::<FlashInfo>() as u32,window:h,flags:2,count:3,timeout:0};
 FlashWindowEx(&mut info);
}}
pub const READINESS_TIMEOUT:&str="UI window readiness timeout";
pub fn activate(process:u32,prefix:&str,origin:Origin)->Result<Activation,String>{
 activate_until(process,prefix,origin,Duration::from_millis(2500),None)
}
// Slow cold starts must not hold the host's IPC dispatcher past the caller deadline.
pub fn activate_deferred(process:u32,prefix:&str,origin:Origin,cancel:&AtomicBool)->Result<Activation,String>{
 activate_until(process,prefix,origin,Duration::from_secs(12),Some(cancel))
}
fn activate_until(process:u32,prefix:&str,origin:Origin,budget:Duration,cancel:Option<&AtomicBool>)->Result<Activation,String>{unsafe{
 let until=Instant::now()+budget;
 let mut configured=null_mut();
 let mut attempted:Option<Instant>=None;
 #[cfg(not(feature="candidate"))]let mut observed=false;
 loop{
  if cancel.is_some_and(|c|c.load(Ordering::Acquire)){return Err("UI activation cancelled".into());}
  let h=locate(process,prefix);
  if !h.is_null()&&(IsWindow(h)==0||pid(h)!=process){return Err("UI window closed".into());}
  if !h.is_null(){
   if configured!=h{
    // Keep the previous return target when reopening the same active window.
    // Do not assign an external window as the Win32 owner of a separate process.
    if origin.process!=process{
     RemovePropW(h,wide(TARGET).as_ptr());RemovePropW(h,wide(TARGET_PID).as_ptr());
     if remember(origin,process)&&IsWindow(origin.window as Hwnd)!=0&&pid(origin.window as Hwnd)==origin.process{
      if SetPropW(h,wide(TARGET).as_ptr(),origin.window as Hwnd)==0||
       SetPropW(h,wide(TARGET_PID).as_ptr(),origin.process as usize as Hwnd)==0{
       RemovePropW(h,wide(TARGET).as_ptr());RemovePropW(h,wide(TARGET_PID).as_ptr());
      }
     }
    }
    configured=h;attempted=None;
   }
   let phase=step(IsWindowVisible(h)!=0,IsIconic(h)!=0,GetForegroundWindow()==h);
   #[cfg(not(feature="candidate"))]
   if !observed&&phase!=Step::Restore{crate::lab_startup::mark("visible",0);observed=true;}
   match phase{
    Step::Restore=>{ShowWindowAsync(h,9);}
    Step::Done=>return Ok(Activation::Foreground),
    Step::Activate=>{
     if attempted.is_none(){
      if !may_activate(origin,foreground()){
       flash(h);return Ok(Activation::Visible);
      }
      // Keep the caller's foreground permission instead of transferring it to the child.
      SetForegroundWindow(h);
      attempted=Some(Instant::now());
     }
     if GetForegroundWindow()==h{return Ok(Activation::Foreground);}
     if attempted.is_some_and(|at|at.elapsed()>=Duration::from_millis(250)){
      // Windows may refuse activation. Visible is not the same as foreground.
      flash(h);return Ok(Activation::Visible);
     }
    }
   }
  }
  if Instant::now()>=until{
   if !h.is_null()&&IsWindow(h)!=0&&pid(h)==process{
    if let Some(result)=visible_result(IsWindowVisible(h)!=0,IsIconic(h)!=0,GetForegroundWindow()==h){
     if result==Activation::Visible{flash(h);}return Ok(result);
    }
   }
   return Err(READINESS_TIMEOUT.into());
  }
  std::thread::sleep(Duration::from_millis(25));
 }
}}
pub fn return_to_origin(){unsafe{
 let ours=std::process::id();let h=GetForegroundWindow();if h.is_null()||pid(h)!=ours{return;}
 let origin=Origin{window:GetPropW(h,wide(TARGET).as_ptr()) as usize,process:GetPropW(h,wide(TARGET_PID).as_ptr()) as usize as u32};
 let target=origin.window as Hwnd;
 if can_return(origin,foreground().process,ours,pid(target))&&IsWindow(target)!=0&&IsWindowVisible(target)!=0&&IsIconic(target)==0{
  // Best effort, without waiting in a retry loop during close.
  SetForegroundWindow(target);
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
 #[test]fn visible_is_not_the_same_as_foreground_and_hidden_is_not_ready(){
  assert_eq!(visible_result(true,false,true),Some(Activation::Foreground));
  assert_eq!(visible_result(true,false,false),Some(Activation::Visible));
  assert_eq!(visible_result(true,true,false),None);
  assert_eq!(visible_result(false,false,false),None);
 }
 #[test]fn explicit_activation_does_not_override_a_new_foreground_window(){
  let o=Origin{window:42,process:10};
  assert!(may_activate(o,o));
  assert!(may_activate(o,Origin::default()));
  assert!(!may_activate(o,Origin{window:43,process:10}));
  assert!(!may_activate(o,Origin{window:43,process:20}));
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
