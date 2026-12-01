//! Capture policy. No content inspection to infer passwords or secrets.
use std::{ffi::c_void,path::Path};
type Handle=*mut c_void;
#[link(name="kernel32")]extern "system"{
 fn OpenProcess(access:u32,inherit:i32,pid:u32)->Handle;
 fn QueryFullProcessImageNameW(process:Handle,flags:u32,name:*mut u16,size:*mut u32)->i32;
 fn CloseHandle(h:Handle)->i32;
 fn GetSystemDirectoryW(buffer:*mut u16,size:u32)->u32;
 fn ProcessIdToSessionId(pid:u32,session:*mut u32)->i32;
 fn GetCurrentProcessId()->u32;
}
#[link(name="user32")]extern "system"{
 fn GetForegroundWindow()->Handle;
 fn GetWindowThreadProcessId(h:Handle,pid:*mut u32)->u32;
}
const BUILTIN:&[&str]=&["keepass.exe","keepassxc.exe","1password.exe","bitwarden.exe"];
const OWN_RESTORE_SOURCES:&[&str]=&["clipboardplugin.exe","clipboard_integrated_host.exe"];
#[derive(Clone,Debug,Default,serde::Serialize,serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Policy{pub exclusions:Vec<String>}
fn normalize(s:&str)->Option<String>{
 let s=s.trim();
 if s.is_empty()||s.len()>128||!s.to_ascii_lowercase().ends_with(".exe")||s.len()<=4||s.chars().any(|c|c.is_control()||matches!(c,'/'|'\\'|':'|'*'|'?'|'<'|'>'|'|'|'"')){return None;}
 Some(s.to_lowercase())
}
impl Policy{
 pub fn checked(exclusions:Vec<String>)->Result<Self,String>{
  if exclusions.len()>24{return Err("Too many exclusions".into());}
  let mut result=Vec::new();
  for s in exclusions{let s=normalize(&s).ok_or("Invalid executable name")?;if !result.contains(&s){result.push(s);}}
  result.sort();Ok(Self{exclusions:result})
 }
 pub fn load(db:&Path)->Result<Self,String>{
  let path=db.parent().ok_or("Privacy directory")?.join("privacy.json");
  match std::fs::symlink_metadata(path){
   Err(e) if e.kind()==std::io::ErrorKind::NotFound=>Ok(Self::default()),
   Err(_)=>Err("Privacy settings unavailable".into()),
   Ok(_)=>{let p=crate::preferences::load::<Self>(db,"privacy.json").ok_or("Invalid privacy settings")?;Self::checked(p.exclusions)}
  }
 }
 pub fn save(&self,db:&Path)->Result<(),String>{crate::preferences::save(db,"privacy.json",self)}
 pub fn excluded(&self,name:&str)->bool{
  let Some(n)=normalize(name)else{return true;};BUILTIN.contains(&n.as_str())||self.exclusions.contains(&n)
 }
}
struct Process(Handle);
impl Drop for Process{fn drop(&mut self){unsafe{CloseHandle(self.0);}}}
fn image_path(pid:u32)->Option<String>{unsafe{
 if pid==0{return None;}
 let p=Process(OpenProcess(0x1000,0,pid));if p.0.is_null(){std::mem::forget(p);return None;}
 let mut buf=vec![0u16;32768];let mut size=buf.len() as u32;
 if QueryFullProcessImageNameW(p.0,0,buf.as_mut_ptr(),&mut size)==0||size==0||size as usize>buf.len(){return None;}
 String::from_utf16(&buf[..size as usize]).ok()
}}
pub fn executable(pid:u32)->Option<String>{
 let path=image_path(pid)?;
 normalize(path.rsplit(['\\','/']).next()?)
}
// A basename alone is insufficient. Require the built-in transport in
// the Windows system directory and in our own session.
fn trusted_rdp_path(path:&str,system:&str)->bool{
 let root=system.trim_end_matches('\\');
 !root.is_empty()&&["rdpclip.exe","mstsc.exe"].into_iter().any(|name|path.eq_ignore_ascii_case(&format!("{root}\\{name}")))
}
pub fn verified_rdp_owner(pid:u32)->bool{unsafe{
 if pid==0{return false;}
 let Some(path)=image_path(pid)else{return false;};
 let mut directory=vec![0u16;32768];
 let n=GetSystemDirectoryW(directory.as_mut_ptr(),directory.len() as u32) as usize;
 if n==0||n>=directory.len(){return false;}
 let Ok(system)=String::from_utf16(&directory[..n])else{return false;};
 let mut owner_session=0;let mut current_session=0;
 ProcessIdToSessionId(pid,&mut owner_session)!=0&&
 ProcessIdToSessionId(GetCurrentProcessId(),&mut current_session)!=0&&
 owner_session==current_session&&trusted_rdp_path(&path,&system)
}}
fn foreground_pid()->u32{unsafe{let mut pid=0;let h=GetForegroundWindow();if !h.is_null(){GetWindowThreadProcessId(h,&mut pid);}pid}}
pub fn check(policy:&Policy,owner:u32)->Result<(),crate::diagnostics::Outcome>{
 use crate::diagnostics::Outcome as O;
 if !crate::allowed(){return Err(O::OwnerExcluded);}
 let Some(source)=executable(owner)else{crate::diagnostics::reason("owner_process_unavailable");return Err(O::OwnerUnknown);};
 if policy.excluded(&source)||OWN_RESTORE_SOURCES.contains(&source.as_str()){crate::diagnostics::reason(&source);return Err(O::OwnerExcluded);}
 let foreground=foreground_pid();
 if foreground!=0&&foreground!=owner{
  let Some(name)=executable(foreground)else{return Err(O::ForegroundUnknown);};
  if policy.excluded(&name){crate::diagnostics::reason(&name);return Err(O::ForegroundExcluded);}
 }
 Ok(())
}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn rdp_requires_exact_system_path(){
  let root=r"C:\Windows\System32";
  assert!(trusted_rdp_path(r"C:\WINDOWS\SYSTEM32\RDPCLIP.EXE",root));
  assert!(trusted_rdp_path(r"C:\Windows\System32\mstsc.exe",root));
  for path in [r"C:\Users\Public\rdpclip.exe",r"C:\Windows\System32\rdpclip.exe.old",r"C:\Windows\System32\other.exe",r"rdpclip.exe",r"C:\Windows\System32\sub\mstsc.exe"]{assert!(!trusted_rdp_path(path,root));}
  assert!(!trusted_rdp_path(r"C:\Windows\System32\rdpclip.exe",""));
 }
 #[test]fn normalized_names_and_builtin(){
  let p=Policy::checked(vec![" PWSH.EXE ".into(),"pwsh.exe".into(),"my app.exe".into()]).unwrap();
  assert_eq!(p.exclusions,vec!["my app.exe","pwsh.exe"]);assert!(p.excluded("PwSh.Exe"));assert!(p.excluded("KeePassXC.exe"));assert!(!p.excluded("notepad.exe"));assert!(!p.excluded("clipboard_integrated_ui.exe"));assert!(!p.excluded("clipboard_integrated_host.exe"));assert!(Policy::checked(vec!["clipboard_integrated_ui.exe".into()]).unwrap().excluded("clipboard_integrated_ui.exe"));
  for name in ["","foo","C:\\secret.exe","../foo.exe","*.exe","foo\n.exe",".exe"]{assert!(Policy::checked(vec![name.into()]).is_err());}
  assert!(Policy::checked(vec!["a.exe".into();25]).is_err());
 }
}
