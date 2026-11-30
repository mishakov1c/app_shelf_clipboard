use clipboard_integrated_lab::{self as storage,Store,Row,Detail};
use iced::{Element,Length,Theme,Task};
use iced::widget::{button,column,container,image,row,scrollable,text,text_input,Column};
use std::{io::Read,path::PathBuf};
const PAGE:usize=100;
struct App{path:PathBuf,en:bool,settings:bool,dark:bool,query:String,filter:usize,page:usize,rows:Vec<Row>,selected:Option<i64>,detail:Option<Detail>,preview:Option<image::Handle>,thumbs:std::collections::HashMap<i64,image::Handle>,error:String}
#[derive(Debug,Clone)]enum Message{Query(String),Filter(usize),Select(i64),Page(i32),Theme,Refresh}
impl App{
 fn new()->Self{
  let args:Vec<String>=std::env::args().collect();
  let mut a=Self{path:PathBuf::from(std::env::var_os("APPSHELF_ICED_LAB_DB").expect("parent path")),en:args.iter().any(|s|s=="--en"),settings:args.iter().any(|s|s=="--settings"),dark:true,query:String::new(),filter:0,page:0,rows:Vec::new(),selected:None,detail:None,preview:None,thumbs:Default::default(),error:String::new()};
  a.reload();a
 }
 fn t<'a>(&self,ru:&'a str,en:&'a str)->&'a str{if self.en{en}else{ru}}
 fn title(&self)->String{if self.settings{self.t("ClipboardPlugin — Настройки","ClipboardPlugin — Settings").into()}else{format!("{} ({})",self.t("AppShelf — Буфер обмена","AppShelf — Clipboard"),self.rows.len())}}
 fn pages(&self)->usize{self.rows.len().div_ceil(PAGE).max(1)}
 fn range(&self)->std::ops::Range<usize>{let from=(self.page*PAGE).min(self.rows.len());from..(from+PAGE).min(self.rows.len())}
 fn reload(&mut self){
  self.error.clear();self.page=0;self.rows.clear();self.selected=None;self.detail=None;self.preview=None;self.thumbs.clear();
  match Store::readonly(&self.path){
   Ok(Some(s))=>match s.rows(&self.query,self.filter){Ok(rows)=>self.rows=rows,Err(e)=>self.error=e},
   Ok(None)=>{},Err(e)=>self.error=e
  }
  self.load_page();
 }
 fn load_page(&mut self){
  self.thumbs.clear();
  if let Ok(Some(s))=Store::readonly(&self.path){
   for i in self.range(){let r=&self.rows[i];if r.kind=="image"{if let Ok(d)=s.detail(r.id){if let Some(rgba)=d.rgba{self.thumbs.insert(r.id,image::Handle::from_rgba(storage::THUMB_WIDTH,storage::THUMB_HEIGHT,rgba));}}}}
  }
  self.select(self.rows.get(self.page*PAGE).map(|r|r.id));
 }
 fn select(&mut self,id:Option<i64>){
  self.selected=id;self.detail=None;self.preview=None;
  if let Some(id)=id{match Store::readonly(&self.path).and_then(|s|s.ok_or("no database".into())).and_then(|s|s.detail(id)){
   Ok(d)=>{self.preview=d.rgba.as_ref().map(|rgba|image::Handle::from_rgba(storage::THUMB_WIDTH,storage::THUMB_HEIGHT,rgba.clone()));self.detail=Some(d);},Err(e)=>self.error=e
  }}
 }
 fn update(&mut self,m:Message){match m{
  Message::Query(q)=>{self.query=q.chars().take(256).collect();self.reload();},Message::Filter(f)=>{self.filter=f;self.reload();},Message::Select(id)=>self.select(Some(id)),
  Message::Page(d)=>{self.page=(self.page as i32+d).clamp(0,self.pages() as i32-1) as usize;self.load_page();},
  Message::Theme=>self.dark=!self.dark,Message::Refresh=>self.reload()
 }}
 fn theme(&self)->Theme{if self.dark{Theme::Dark}else{Theme::Light}}
 fn kind<'a>(&self,k:&'a str)->&'a str{match k{"text"=>self.t("Текст","Text"),"image"=>self.t("Изображение","Image"),"files"=>self.t("Файлы","Files"),_=>k}}
 fn view(&self)->Element<'_,Message>{
  let theme=button(if self.dark{self.t("Светлая","Light")}else{self.t("Тёмная","Dark")}).on_press(Message::Theme);
  let refresh=button(self.t("Обновить","Refresh")).on_press(Message::Refresh);
  if self.settings{return container(column![row![text(self.t("Настройки буфера обмена","Clipboard settings")).size(24).width(Length::Fill),theme],text(self.t("Экспериментальный режим. Захват только тестовых данных после явного разрешения стендом.","Experiment. Synthetic capture only after explicit test-harness opt-in.")).size(17),text(format!("{}: {}",self.t("Записей","Entries"),self.rows.len())),refresh,text(self.t("Рабочие настройки будут добавлены после приёмки.","Production settings are deferred until acceptance."))].spacing(16)).padding(20).width(Length::Fill).height(Length::Fill).into();}
  let header=row![text(self.t("История буфера","Clipboard history")).size(24).width(Length::Fill),refresh,theme].spacing(10);
  let names=[self.t("Всё","All"),self.t("Текст","Text"),self.t("Изображения","Images"),self.t("Файлы","Files")];
  let filters=row(names.iter().enumerate().map(|(i,v)|button(text(*v)).on_press(Message::Filter(i)).style(if i==self.filter{button::primary}else{button::secondary}).into())).spacing(8);
  let mut rows=Column::new().spacing(4);
  for i in self.range(){let r=&self.rows[i];
   let thumb:Element<'_,Message>=if let Some(handle)=self.thumbs.get(&r.id){image(handle.clone()).width(52).height(40).into()}else{container(text(self.kind(&r.kind)).size(11)).width(52).height(40).center_x(52).center_y(40).into()};
   let label=column![text(&r.title).size(14),text(self.kind(&r.kind)).size(11)].spacing(3);
   rows=rows.push(button(row![thumb,label].spacing(8).align_y(iced::Alignment::Center)).width(Length::Fill).height(54).on_press(Message::Select(r.id)).style(if self.selected==Some(r.id){button::primary}else{button::secondary}));
  }
  let list=container(scrollable(rows).height(Length::Fill)).padding(6).width(390).height(Length::Fill).style(container::rounded_box);
  let mut preview=column![text(self.t("Предпросмотр","Preview")).size(20)].spacing(12);
  if let Some(handle)=&self.preview{preview=preview.push(image(handle.clone()).width(Length::Fill).height(192));}
  if let Some(d)=&self.detail{preview=preview.push(scrollable(text(&d.body).size(15)));}else{preview=preview.push(text(self.t("Нет записей","No entries")));}
  if !self.error.is_empty(){preview=preview.push(text(&self.error));}
  let details=container(preview).padding(16).width(Length::Fill).height(Length::Fill).style(container::rounded_box);
  let footer=row![text(format!("{}: {} | {}: {}/{}",self.t("Записей","Entries"),self.rows.len(),self.t("Страница","Page"),self.page+1,self.pages())).size(13).width(Length::Fill),button(self.t("Назад","Previous")).on_press(Message::Page(-1)),button(self.t("Далее","Next")).on_press(Message::Page(1))].spacing(8);
  container(column![header,text_input(self.t("Поиск","Search history"),&self.query).on_input(Message::Query),filters,row![list,details].spacing(12).height(Length::Fill),footer].spacing(10)).padding(20).width(Length::Fill).height(Length::Fill).into()
 }
}
fn main()->iced::Result{
 if !storage::allowed(){std::process::exit(2);}
 let path=PathBuf::from(std::env::var_os("APPSHELF_ICED_LAB_DB").expect("parent path"));
 if path.file_name().and_then(|p|p.to_str())!=Some("lab-history.sqlite"){std::process::exit(2);}
 // An inherited anonymous pipe is held open by the parent; EOF also ends UI on parent crash.
 std::thread::spawn(||{let mut input=std::io::stdin().lock();let mut b=[0u8;1];let _=input.read(&mut b);std::process::exit(0);});
 iced::application(App::title,App::update,App::view).theme(App::theme).window_size((900.0,600.0)).run_with(||(App::new(),Task::none()))
}
