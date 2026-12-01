//! Presentation only. Internal format IDs and serialized history remain unchanged.
pub const ORDER:[&str;7]=["unicode","html","rtf","png","dib","dibv5","files"];
pub fn sort(ids:&mut [String]){ids.sort_by_key(|id|ORDER.iter().position(|s|s==id).unwrap_or(ORDER.len()));}
pub fn name(id:&str,en:bool)->&'static str{
 match (id,en){
  ("unicode",true)=>"Plain text (TXT)",("unicode",false)=>"Обычный текст (TXT)",
  ("html",_)=>"HTML",("rtf",true)=>"Formatted text (RTF)",("rtf",false)=>"Форматированный текст (RTF)",
  ("png",true)=>"Image (PNG)",("png",false)=>"Изображение (PNG)",
  ("dib",true)=>"Image (DIB)",("dib",false)=>"Изображение (DIB)",
  ("dibv5",true)=>"Image (DIBV5)",("dibv5",false)=>"Изображение (DIBV5)",
  ("files",true)=>"Files",("files",false)=>"Файлы",
  (_,true)=>"Unknown format",(_,false)=>"Неизвестный формат"
 }
}
pub fn badges(ids:&[String],en:bool)->String{
 ORDER.into_iter().filter(|id|ids.iter().any(|s|s==id)).map(|id|match id{
  "unicode"=>"TXT","html"=>"HTML","rtf"=>"RTF","png"=>"PNG","dib"=>"DIB","dibv5"=>"DIBV5",
  _=>if en{"FILES"}else{"ФАЙЛЫ"}
 }).collect::<Vec<_>>().join(" · ")
}
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct Choice{pub id:String,pub en:bool}
impl std::fmt::Display for Choice{
 fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result{f.write_str(name(&self.id,self.en))}
}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn menu_and_badges_share_order_in_both_locales(){
  let mut ids=ORDER.into_iter().rev().map(str::to_owned).collect::<Vec<_>>();
  sort(&mut ids);assert_eq!(ids,ORDER);
  for en in [false,true]{
   let choices=ids.iter().map(|id|Choice{id:id.clone(),en}).collect::<Vec<_>>();
   assert_eq!(choices.iter().map(|c|c.id.as_str()).collect::<Vec<_>>(),ORDER);
   assert!(badges(&ids,en).starts_with("TXT · HTML · RTF"));
  }
 }
 #[test]fn compact_badges_include_every_format_and_localize_files(){
  let ids=ORDER.into_iter().rev().map(str::to_owned).collect::<Vec<_>>();
  assert_eq!(badges(&ids,true),"TXT · HTML · RTF · PNG · DIB · DIBV5 · FILES");
  assert_eq!(badges(&ids,false),"TXT · HTML · RTF · PNG · DIB · DIBV5 · ФАЙЛЫ");
 }
 #[test]fn preview_choices_keep_internal_identity_and_never_show_unicode(){
  for en in [true,false]{for id in ORDER{
   let choice=Choice{id:id.into(),en};assert!(!choice.to_string().contains("unicode"));
   assert_eq!(choice.id,id);assert!(!choice.to_string().is_empty());
  }}
  assert_eq!(name("unicode",true),"Plain text (TXT)");assert_eq!(name("unicode",false),"Обычный текст (TXT)");
 }
}
