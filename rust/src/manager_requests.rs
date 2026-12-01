//! Bounded single-flight manager IPC. Explicit settings requests outrank background status.
#[derive(Default)]
pub struct Requests{pending:Option<u32>,settings_queued:bool}
impl Requests{
 pub fn request(&mut self,key:u32)->Option<u32>{
  if self.pending.is_some(){
   if key==0x106&&self.pending!=Some(0x106){self.settings_queued=true;}
   return None;
  }
  self.pending=Some(key);Some(key)
 }
 pub fn complete(&mut self,tag:u32)->Option<u32>{
  if !matches!((self.pending,tag),(Some(0x107),7)|(Some(0x106),8)){return None;}
  self.pending=None;
  if std::mem::take(&mut self.settings_queued){self.request(0x106)}else{None}
 }
 pub fn pending(&self)->bool{self.pending.is_some()}
 pub fn clear(&mut self){*self=Self::default();}
}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn settings_survive_status_and_duplicate_clicks_are_coalesced(){
  let mut q=Requests::default();assert_eq!(q.request(0x107),Some(0x107));
  for _ in 0..20{assert_eq!(q.request(0x106),None);assert_eq!(q.request(0x107),None);}
  assert_eq!(q.complete(7),Some(0x106));assert!(q.pending());
  assert_eq!(q.request(0x106),None);assert_eq!(q.request(0x107),None);
  assert_eq!(q.complete(8),None);assert!(!q.pending());
 }
 #[test]fn no_resend_on_unrelated_reply_and_channel_can_reset(){
  let mut q=Requests::default();q.request(0x106);assert_eq!(q.complete(7),None);assert!(q.pending());
  q.clear();assert_eq!(q.request(0x106),Some(0x106));assert_eq!(q.complete(8),None);assert!(!q.pending());
 }
}
