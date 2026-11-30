// Shared synthetic data only. No clipboard, files, database or AppShelf IPC.
pub const PAGE:usize=100;
pub const TITLE:&str="Clipboard UI Lab";
pub const THUMB_W:usize=128;
pub const THUMB_H:usize=96;
pub const FILTERS:[&str;4]=["All","Text","Images","Files"];
#[derive(Clone,Copy,PartialEq,Eq,Debug)]pub enum Kind{Text,Image,Files}
impl Kind{pub fn name(self)->&'static str{match self{Self::Text=>"Text",Self::Image=>"Image",Self::Files=>"Files"}}}
pub struct Entry{pub kind:Kind,pub title:String,pub body:String,pub image:usize}
pub struct Lab{pub rows:Vec<Entry>,pub query:String,pub filter:usize,pub dark:bool,pub page:usize,pub selected:Option<usize>,pub matches:Vec<usize>}
impl Lab{
 pub fn new()->Self{
  let args:Vec<String>=std::env::args().collect();
  let query=args.windows(2).find(|v|v[0]=="--query").map(|v|v[1].clone()).unwrap_or_default();
  let rows=(0..5000).map(|i|{
   let marker=if i%100==0{" marker"}else{""};
   let kind=match i%10{0=>Kind::Image,1=>Kind::Files,_=>Kind::Text};
   let (title,body)=match kind{
    Kind::Image=>(format!("Image {i:04}{marker}"),format!("Synthetic image {i:04} · 128 × 96 pixels\nGenerated color pattern.")),
    Kind::Files=>(format!("Files {i:04}{marker}"),format!("C:\\AppShelf-Lab\\fixture-{i:04}-a.txt\nC:\\AppShelf-Lab\\fixture-{i:04}-b.txt")),
    Kind::Text=>(format!("Text {i:04}{marker}"),format!("Synthetic clipboard entry {i:04}{marker}\n{}", "Sample text for clipboard history. ".repeat(40)))
   };
   Entry{kind,title,body,image:(i/10)%8}
  }).collect();
  let mut s=Self{rows,query,filter:0,dark:!args.iter().any(|a|a=="--light"),page:0,selected:None,matches:Vec::new()};
  s.refresh();s
 }
 pub fn refresh(&mut self){
  let q=self.query.to_lowercase();
  self.matches=self.rows.iter().enumerate().filter(|(_,e)|{
   let kind_ok=match self.filter{1=>e.kind==Kind::Text,2=>e.kind==Kind::Image,3=>e.kind==Kind::Files,_=>true};
   kind_ok&&(q.is_empty()||e.title.to_lowercase().contains(&q)||e.body.to_lowercase().contains(&q))
  }).map(|(i,_)|i).collect();
  self.page=0;self.selected=self.matches.first().copied();
 }
 pub fn indices(&self)->&[usize]{let from=self.page*PAGE; &self.matches[from.min(self.matches.len())..(from+PAGE).min(self.matches.len())]}
 pub fn pages(&self)->usize{self.matches.len().div_ceil(PAGE).max(1)}
 pub fn go(&mut self,delta:i32){self.page=(self.page as i32+delta).clamp(0,self.pages() as i32-1) as usize;self.selected=self.indices().first().copied();}
 pub fn selected(&self)->Option<&Entry>{self.selected.and_then(|i|self.rows.get(i))}
 pub fn status(&self)->String{format!("{} of 5000 records  |  Page {} / {}",self.matches.len(),self.page+1,self.pages())}
}
pub fn pixels(seed:usize)->Vec<u8>{
 let mut out=Vec::with_capacity(THUMB_W*THUMB_H*4);
 for y in 0..THUMB_H{for x in 0..THUMB_W{
  let stripe=((x/16+y/12+seed)%2)*45;
  out.extend_from_slice(&[((x*2+seed*31)%256) as u8,((y*2+stripe)%256) as u8,((seed*33+x+y)%256) as u8,255]);
 }}out
}
pub fn allowed()->bool{
 std::env::var("GITHUB_ACTIONS").as_deref()==Ok("true")&&std::env::var("RUNNER_ENVIRONMENT").as_deref()==Ok("github-hosted")&&std::env::var("RUNNER_OS").as_deref()==Ok("Windows")
}
#[cfg(test)]mod tests{use super::*;#[test]fn fixture(){let mut s=Lab::new();assert_eq!(s.rows.len(),5000);s.query="marker".into();s.refresh();assert_eq!(s.matches.len(),50);s.filter=1;s.refresh();assert_eq!(s.matches.len(),0);s.query.clear();s.refresh();assert_eq!(s.matches.len(),4000);s.go(1);assert_eq!(s.indices().len(),100);assert_eq!(pixels(0).len(),128*96*4);}}
