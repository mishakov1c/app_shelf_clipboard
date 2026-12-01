//! Session-only diagnostics. No payload, paths, PIDs, disk logs or telemetry.
//! Only rejected EXE basenames, fixed marker names and categorical marker states.
use std::cell::RefCell;
thread_local!{static REASON:RefCell<Option<String>>=const{RefCell::new(None)};}
thread_local!{static MARKERS:RefCell<[MarkerState;2]>=const{RefCell::new([MarkerState::NotChecked;2])};}
thread_local!{static OMITTED:RefCell<u8>=const{RefCell::new(0)};}
pub fn omit(format:u8){OMITTED.with(|v|*v.borrow_mut()|=format);}
pub fn omitted()->u8{OMITTED.with(|v|*v.borrow())}
fn take_omitted()->u8{OMITTED.with(|v|std::mem::take(&mut *v.borrow_mut()))}
fn zero(value:&u8)->bool{*value==0}
#[derive(Debug,Clone,Copy,PartialEq,Eq,serde::Serialize,serde::Deserialize)]
#[serde(rename_all="snake_case")]
pub enum MarkerState{NotChecked,Absent,Deny,Allow,InvalidValue,InvalidSize,ReadError}
pub const MARKER_NAMES:[&str;2]=["CanIncludeInClipboardHistory","CanUploadToCloudClipboard"];
impl MarkerState{
 pub fn allows(self)->bool{matches!(self,Self::Absent|Self::Allow)}
}
// Classify only the DWORD flag. Never retain or serialize its bytes or arbitrary value.
pub fn classify_marker(size:Result<usize,()>,read:impl FnOnce()->Result<[u8;4],()>)->MarkerState{
 match size{
  Err(())=>MarkerState::ReadError,
  Ok(4)=>match read(){Err(())=>MarkerState::ReadError,Ok([0,0,0,0])=>MarkerState::Deny,Ok([1,0,0,0])=>MarkerState::Allow,Ok(_)=>MarkerState::InvalidValue},
  Ok(_)=>MarkerState::InvalidSize
 }
}
pub fn marker(index:usize,state:MarkerState){MARKERS.with(|v|v.borrow_mut()[index]=state);}
#[cfg(test)]pub fn check_markers(read:impl FnMut(usize)->Result<MarkerState,Outcome>)->Result<(),Outcome>{check_markers_for_source(false,read)}
pub fn check_markers_for_source(rdp:bool,mut read:impl FnMut(usize)->Result<MarkerState,Outcome>)->Result<(),Outcome>{
 for (index,name) in MARKER_NAMES.into_iter().enumerate(){
  let state=match read(index){Ok(state)=>state,Err(outcome)=>{marker(index,MarkerState::ReadError);return Err(outcome)}};
  marker(index,state);
  // Local history only: verified RDP transport may set both history/cloud deny DWORDs.
  // Other markers, malformed values and unreadable flags remain terminal.
  if rdp&&state==MarkerState::Deny{reason("rdp_marker_override");continue;}
  if !state.allows(){reason(name);return Err(Outcome::PrivateMarker);}
 }
 Ok(())
}
fn take_markers()->Option<[MarkerState;2]>{MARKERS.with(|v|{
 let states=std::mem::replace(&mut *v.borrow_mut(),[MarkerState::NotChecked;2]);
 (states!=[MarkerState::NotChecked;2]).then_some(states)
})}
pub fn reason(s:&str){REASON.with(|v|*v.borrow_mut()=Some(s.chars().scan(0usize,|n,c|{*n+=c.len_utf8();(*n<=120).then_some(c)}).collect()));}
pub fn clear_reason(){REASON.with(|v|{v.borrow_mut().take();});take_markers();take_omitted();}
fn take_reason()->Option<String>{REASON.with(|v|v.borrow_mut().take())}
pub fn used_rdp_override()->bool{REASON.with(|v|v.borrow().as_deref()==Some("rdp_marker_override"))}
#[derive(Debug,Clone,Copy,PartialEq,Eq,serde::Serialize,serde::Deserialize)]
#[serde(rename_all="snake_case")]
pub enum Outcome{Saved,Duplicate,SameSequence,Changed,OwnerUnknown,OwnerExcluded,ForegroundExcluded,ForegroundUnknown,PrivateMarker,Unsupported,Unavailable,TooLarge,Busy,StorageError}
impl Outcome{pub const ALL:[Self;14]=[Self::Saved,Self::Duplicate,Self::SameSequence,Self::Changed,Self::OwnerUnknown,Self::OwnerExcluded,Self::ForegroundExcluded,Self::ForegroundUnknown,Self::PrivateMarker,Self::Unsupported,Self::Unavailable,Self::TooLarge,Self::Busy,Self::StorageError];}
#[derive(Debug,Clone,serde::Serialize,serde::Deserialize)]
pub struct Event{pub at:i64,pub outcome:Outcome,#[serde(default,skip_serializing_if="Option::is_none")]pub detail:Option<String>,#[serde(default,skip_serializing_if="Option::is_none")]pub markers:Option<[MarkerState;2]>,#[serde(default,skip_serializing_if="zero")]pub omitted:u8}
#[derive(Debug,Clone,Default,serde::Serialize,serde::Deserialize)]
pub struct Diagnostics{pub counts:[u64;14],pub recent:Vec<Event>,pub changed_retries:u64,pub recovered_after_change:u64}
impl Diagnostics{
 pub fn add(&mut self,o:Outcome){let n=o as usize;self.counts[n]=self.counts[n].saturating_add(1);if self.recent.len()>=12{self.recent.remove(0);}let detail=take_reason();let detail=if matches!(o,Outcome::OwnerExcluded|Outcome::ForegroundExcluded|Outcome::PrivateMarker|Outcome::OwnerUnknown)||matches!(o,Outcome::Saved|Outcome::Duplicate)&&detail.as_deref()==Some("rdp_marker_override"){detail}else{None};self.recent.push(Event{at:crate::storage::now_ms(),outcome:o,detail,markers:take_markers(),omitted:take_omitted()});}
 pub fn total(&self)->u64{self.counts.iter().fold(0u64,|a,b|a.saturating_add(*b))}
}
// Each attempt samples a new independently validated clipboard snapshot.
pub fn retry_capture<E>(d:&mut Diagnostics,mut capture:impl FnMut(bool)->Result<Outcome,E>,mut delay:impl FnMut())->Result<Outcome,E>{
 let mut changed=false;
 for attempt in 0..5{
  clear_reason();let o=capture(attempt==4)?;
  if attempt<4&&matches!(o,Outcome::Busy|Outcome::Changed|Outcome::Unavailable|Outcome::OwnerUnknown){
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
 #[test]fn verified_rdp_marker_override_is_narrow(){
  for rdp in [false,true]{
   for first in [MarkerState::Absent,MarkerState::Allow,MarkerState::Deny,MarkerState::InvalidValue,MarkerState::InvalidSize,MarkerState::ReadError]{
    for second in [MarkerState::Absent,MarkerState::Allow,MarkerState::Deny,MarkerState::InvalidValue,MarkerState::InvalidSize,MarkerState::ReadError]{
     clear_reason();let result=check_markers_for_source(rdp,|i|Ok([first,second][i]));
     assert_eq!(result.is_ok(),(first.allows()||rdp&&first==MarkerState::Deny)&&(second.allows()||rdp&&second==MarkerState::Deny));
     if result.is_ok()&&rdp&&(first==MarkerState::Deny||second==MarkerState::Deny){assert!(used_rdp_override());let mut d=Diagnostics::default();d.add(Outcome::Saved);assert_eq!(d.recent[0].detail.as_deref(),Some("rdp_marker_override"));}
    }
   }
  }
 }
 #[test]fn rdp_both_explicit_denials_match_reported_case(){
  clear_reason();
  assert_eq!(check_markers_for_source(true,|_|Ok(MarkerState::Deny)),Ok(()));
  assert!(used_rdp_override());
  let mut d=Diagnostics::default();d.add(Outcome::Saved);
  assert_eq!(d.recent[0].markers,Some([MarkerState::Deny;2]));
  assert_eq!(d.recent[0].detail.as_deref(),Some("rdp_marker_override"));
  clear_reason();assert_eq!(check_markers_for_source(false,|_|Ok(MarkerState::Deny)),Err(Outcome::PrivateMarker));
  clear_reason();assert_eq!(check_markers_for_source(true,|i|if i==0{Ok(MarkerState::Deny)}else{Err(Outcome::Unavailable)}),Err(Outcome::Unavailable));
 }
 #[test]fn unknown_owner_retry_is_bounded_and_categorical(){
  let mut d=Diagnostics::default();let mut tries=0;let mut waits=0;
  let result=retry_capture(&mut d,|_|{tries+=1;reason("owner_window_missing");Ok::<_,()>(Outcome::OwnerUnknown)},||waits+=1).unwrap();
  d.add(result);assert_eq!(tries,5);assert_eq!(waits,4);assert_eq!(d.recent[0].detail.as_deref(),Some("owner_window_missing"));
  let mut tries=0;
  assert_eq!(retry_capture(&mut d,|_|{tries+=1;Ok::<_,()>(if tries==1{Outcome::OwnerUnknown}else{Outcome::Saved})},||{}).unwrap(),Outcome::Saved);
  assert_eq!(tries,2);
 }
 #[test]fn marker_categories_preserve_fail_closed_policy(){
  assert!(MarkerState::Absent.allows());assert!(MarkerState::Allow.allows());
  for (bytes,want) in [([0,0,0,0],MarkerState::Deny),([1,0,0,0],MarkerState::Allow),([2,0,0,0],MarkerState::InvalidValue),([255;4],MarkerState::InvalidValue)]{
   let got=classify_marker(Ok(4),||Ok(bytes));assert_eq!(got,want);assert_eq!(got.allows(),bytes==[1,0,0,0]);
  }
  for size in [0,1,2,3,5,8,usize::MAX]{let state=classify_marker(Ok(size),||panic!("must not read wrong-sized data"));assert_eq!(state,MarkerState::InvalidSize);assert!(!state.allows());}
  assert_eq!(classify_marker(Err(()),||panic!("must not read after size error")),MarkerState::ReadError);
  assert_eq!(classify_marker(Ok(4),||Err(())),MarkerState::ReadError);
  for state in [MarkerState::NotChecked,MarkerState::Deny,MarkerState::InvalidValue,MarkerState::InvalidSize,MarkerState::ReadError]{assert!(!state.allows());}
 }
 #[test]fn both_markers_are_categorical_bounded_and_not_reused(){
  clear_reason();let mut d=Diagnostics::default();
  for index in 0..2{
   for state in [MarkerState::Absent,MarkerState::Deny,MarkerState::Allow,MarkerState::InvalidValue,MarkerState::InvalidSize,MarkerState::ReadError]{
    marker(index,state);d.add(if state.allows(){Outcome::Saved}else{Outcome::PrivateMarker});
    assert_eq!(d.recent.last().unwrap().markers.unwrap()[index],state);
    d.add(Outcome::SameSequence);assert!(d.recent.last().unwrap().markers.is_none());
   }
  }
  marker(0,MarkerState::Deny);clear_reason();d.add(Outcome::Saved);assert!(d.recent.last().unwrap().markers.is_none());
  let mut d=Diagnostics::default();
  for _ in 0..12{reason(&"я".repeat(60));marker(0,MarkerState::InvalidValue);marker(1,MarkerState::InvalidValue);omit(31);d.add(Outcome::PrivateMarker);}
  d.counts=[u64::MAX;14];d.changed_retries=u64::MAX;d.recovered_after_change=u64::MAX;
  let bytes=serde_json::to_vec(&(d,true,false)).unwrap();assert!(bytes.len()<=4096,"diagnostic frame {} bytes",bytes.len());
  let json=String::from_utf8(bytes).unwrap();assert!(!json.contains("payload"));assert!(json.contains("[\"invalid_value\",\"invalid_value\"]"));
 }
 #[test]fn marker_retry_discards_previous_attempt_states(){
  let mut d=Diagnostics::default();let mut attempt=0;
  let outcome=retry_capture(&mut d,|_|{attempt+=1;marker(0,if attempt==1{MarkerState::Allow}else{MarkerState::Deny});Ok::<_,()>(if attempt==1{Outcome::Changed}else{Outcome::PrivateMarker})},||{}).unwrap();
  d.add(outcome);assert_eq!(attempt,2);assert_eq!(d.recent[0].markers,Some([MarkerState::Deny,MarkerState::NotChecked]));
 }
 #[test]fn marker_checks_keep_order_and_terminal_outcomes(){
  for index in 0..2{
   for state in [MarkerState::Deny,MarkerState::InvalidValue,MarkerState::InvalidSize,MarkerState::ReadError]{
    clear_reason();let mut calls=0;
    assert_eq!(check_markers(|i|{calls+=1;Ok(if i==index{state}else{MarkerState::Allow})}),Err(Outcome::PrivateMarker));
    assert_eq!(calls,index+1);let mut d=Diagnostics::default();d.add(Outcome::PrivateMarker);
    assert_eq!(d.recent[0].detail.as_deref(),Some(MARKER_NAMES[index]));
    let states=d.recent[0].markers.unwrap();assert_eq!(states[index],state);
    if index==0{assert_eq!(states[1],MarkerState::NotChecked);}
   }
  }
  clear_reason();assert_eq!(check_markers(|_|Ok(MarkerState::Allow)),Ok(()));
  let mut d=Diagnostics::default();d.add(Outcome::Saved);assert_eq!(d.recent[0].markers,Some([MarkerState::Allow;2]));
  clear_reason();assert_eq!(check_markers(|_|Err(Outcome::Unavailable)),Err(Outcome::Unavailable));
  d.add(Outcome::Unavailable);assert_eq!(d.recent[1].markers,Some([MarkerState::ReadError,MarkerState::NotChecked]));
 }
 #[test]fn retry_changed_then_save(){let mut d=Diagnostics::default();let mut results=[Outcome::Changed,Outcome::Busy,Outcome::Saved].into_iter();let mut waits=0;let o=retry_capture(&mut d,|_|Ok::<_,()>(results.next().unwrap()),||waits+=1).unwrap();assert_eq!(o,Outcome::Saved);assert_eq!(waits,2);assert_eq!(d.changed_retries,1);assert_eq!(d.recovered_after_change,1);}
 #[test]fn retry_bounded_and_privacy_terminal(){
  let mut d=Diagnostics::default();let mut tries=0;let o=retry_capture(&mut d,|_|{tries+=1;Ok::<_,()>(Outcome::Changed)},||{}).unwrap();assert_eq!(o,Outcome::Changed);assert_eq!(tries,5);assert_eq!(d.changed_retries,4);assert_eq!(d.recovered_after_change,0);
  for terminal in [Outcome::PrivateMarker,Outcome::OwnerExcluded,Outcome::ForegroundExcluded,Outcome::Unsupported,Outcome::TooLarge]{
    let mut results=[Outcome::Changed,terminal].into_iter();let o=retry_capture(&mut d,|_|Ok::<_,()>(results.next().unwrap()),||{}).unwrap();assert_eq!(o,terminal);
  }
  assert_eq!(d.recovered_after_change,0);
 }
 #[test]fn unavailable_retries_are_bounded_and_fallback_is_last_only(){
  let mut d=Diagnostics::default();let mut tries=0;let mut waits=0;
  let o=retry_capture(&mut d,|last|{tries+=1;assert_eq!(last,tries==5);Ok::<_,()>(if last{omit(2);Outcome::Saved}else{Outcome::Unavailable})},||waits+=1).unwrap();
  d.add(o);assert_eq!(tries,5);assert_eq!(waits,4);assert_eq!(d.recent[0].omitted,2);
  d.add(Outcome::SameSequence);assert_eq!(d.recent[1].omitted,0);
  let mut tries=0;let o=retry_capture(&mut d,|_|{tries+=1;Ok::<_,()>(if tries==1{Outcome::Unavailable}else{Outcome::PrivateMarker})},||{}).unwrap();
  assert_eq!(o,Outcome::PrivateMarker);assert_eq!(tries,2);
 }
 #[test]fn diagnostic_reason_is_bounded_and_not_reused(){let mut d=Diagnostics::default();reason("clipboard_integrated_ui.exe");d.add(Outcome::ForegroundExcluded);assert_eq!(d.recent[0].detail.as_deref(),Some("clipboard_integrated_ui.exe"));d.add(Outcome::Saved);assert_eq!(d.recent[1].detail,None);for _ in 0..20{reason(&"я".repeat(200));d.add(Outcome::PrivateMarker);}assert!(d.recent.iter().all(|e|e.detail.as_ref().unwrap().len()<=120));assert!(serde_json::to_vec(&d).unwrap().len()<4096);}
 #[test]fn bounded_and_counted(){let mut d=Diagnostics::default();for _ in 0..50{d.add(Outcome::Busy);}d.add(Outcome::Saved);assert_eq!(d.total(),51);assert_eq!(d.recent.len(),12);assert_eq!(d.counts[Outcome::Busy as usize],50);assert_eq!(d.recent.last().unwrap().outcome,Outcome::Saved);assert!(serde_json::to_vec(&d).unwrap().len()<4096);}
}
