//! Session-only diagnostics. Never store payload, paths, executable names or PIDs.
#[derive(Debug,Clone,Copy,PartialEq,Eq,serde::Serialize,serde::Deserialize)]
#[serde(rename_all="snake_case")]
pub enum Outcome{Saved,Duplicate,SameSequence,Changed,OwnerUnknown,OwnerExcluded,ForegroundExcluded,ForegroundUnknown,PrivateMarker,Unsupported,Unavailable,TooLarge,Busy,StorageError}
impl Outcome{pub const ALL:[Self;14]=[Self::Saved,Self::Duplicate,Self::SameSequence,Self::Changed,Self::OwnerUnknown,Self::OwnerExcluded,Self::ForegroundExcluded,Self::ForegroundUnknown,Self::PrivateMarker,Self::Unsupported,Self::Unavailable,Self::TooLarge,Self::Busy,Self::StorageError];}
#[derive(Debug,Clone,serde::Serialize,serde::Deserialize)]
pub struct Event{pub at:i64,pub outcome:Outcome}
#[derive(Debug,Clone,Default,serde::Serialize,serde::Deserialize)]
pub struct Diagnostics{pub counts:[u64;14],pub recent:Vec<Event>,pub changed_retries:u64,pub recovered_after_change:u64}
impl Diagnostics{
 pub fn add(&mut self,o:Outcome){let n=o as usize;self.counts[n]=self.counts[n].saturating_add(1);if self.recent.len()>=12{self.recent.remove(0);}self.recent.push(Event{at:crate::storage::now_ms(),outcome:o});}
 pub fn total(&self)->u64{self.counts.iter().fold(0u64,|a,b|a.saturating_add(*b))}
}
// Each attempt samples a new independently validated clipboard snapshot.
pub fn retry_capture<E>(d:&mut Diagnostics,mut capture:impl FnMut()->Result<Outcome,E>,mut delay:impl FnMut())->Result<Outcome,E>{
 let mut changed=false;
 for attempt in 0..5{
  let o=capture()?;
  if attempt<4&&matches!(o,Outcome::Busy|Outcome::Changed){
   if o==Outcome::Changed{changed=true;d.changed_retries=d.changed_retries.saturating_add(1);}
   delay();continue;
  }
  if changed&&matches!(o,Outcome::Saved|Outcome::Duplicate){d.recovered_after_change=d.recovered_after_change.saturating_add(1);}
  return Ok(o);
 }
 unreachable!()
}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn retry_changed_then_save(){let mut d=Diagnostics::default();let mut results=[Outcome::Changed,Outcome::Busy,Outcome::Saved].into_iter();let mut waits=0;let o=retry_capture(&mut d,||Ok::<_,()>(results.next().unwrap()),||waits+=1).unwrap();assert_eq!(o,Outcome::Saved);assert_eq!(waits,2);assert_eq!(d.changed_retries,1);assert_eq!(d.recovered_after_change,1);}
 #[test]fn retry_bounded_and_privacy_terminal(){
  let mut d=Diagnostics::default();let mut tries=0;let o=retry_capture(&mut d,||{tries+=1;Ok::<_,()>(Outcome::Changed)},||{}).unwrap();assert_eq!(o,Outcome::Changed);assert_eq!(tries,5);assert_eq!(d.changed_retries,4);assert_eq!(d.recovered_after_change,0);
  for terminal in [Outcome::PrivateMarker,Outcome::OwnerExcluded,Outcome::ForegroundExcluded,Outcome::Unsupported,Outcome::TooLarge]{
   let mut results=[Outcome::Changed,terminal].into_iter();let o=retry_capture(&mut d,||Ok::<_,()>(results.next().unwrap()),||{}).unwrap();assert_eq!(o,terminal);
  }
  assert_eq!(d.recovered_after_change,0);
 }
 #[test]fn bounded_and_counted(){let mut d=Diagnostics::default();for _ in 0..50{d.add(Outcome::Busy);}d.add(Outcome::Saved);assert_eq!(d.total(),51);assert_eq!(d.recent.len(),12);assert_eq!(d.counts[Outcome::Busy as usize],50);assert_eq!(d.recent.last().unwrap().outcome,Outcome::Saved);assert!(serde_json::to_vec(&d).unwrap().len()<4096);}
}
