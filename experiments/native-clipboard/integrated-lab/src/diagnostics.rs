//! Session-only diagnostics. Never store payload, paths, executable names or PIDs.
#[derive(Debug,Clone,Copy,PartialEq,Eq,serde::Serialize,serde::Deserialize)]
#[serde(rename_all="snake_case")]
pub enum Outcome{Saved,Duplicate,SameSequence,Changed,OwnerUnknown,OwnerExcluded,ForegroundExcluded,ForegroundUnknown,PrivateMarker,Unsupported,Unavailable,TooLarge,Busy,StorageError}
impl Outcome{pub const ALL:[Self;14]=[Self::Saved,Self::Duplicate,Self::SameSequence,Self::Changed,Self::OwnerUnknown,Self::OwnerExcluded,Self::ForegroundExcluded,Self::ForegroundUnknown,Self::PrivateMarker,Self::Unsupported,Self::Unavailable,Self::TooLarge,Self::Busy,Self::StorageError];}
#[derive(Debug,Clone,serde::Serialize,serde::Deserialize)]
pub struct Event{pub at:i64,pub outcome:Outcome}
#[derive(Debug,Clone,Default,serde::Serialize,serde::Deserialize)]
pub struct Diagnostics{pub counts:[u64;14],pub recent:Vec<Event>}
impl Diagnostics{
 pub fn add(&mut self,o:Outcome){let n=o as usize;self.counts[n]=self.counts[n].saturating_add(1);if self.recent.len()>=12{self.recent.remove(0);}self.recent.push(Event{at:crate::storage::now_ms(),outcome:o});}
 pub fn total(&self)->u64{self.counts.iter().fold(0u64,|a,b|a.saturating_add(*b))}
}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn bounded_and_counted(){let mut d=Diagnostics::default();for _ in 0..50{d.add(Outcome::Busy);}d.add(Outcome::Saved);assert_eq!(d.total(),51);assert_eq!(d.recent.len(),12);assert_eq!(d.counts[Outcome::Busy as usize],50);assert_eq!(d.recent.last().unwrap().outcome,Outcome::Saved);assert!(serde_json::to_vec(&d).unwrap().len()<4096);}
}
