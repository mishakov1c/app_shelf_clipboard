use clipboard_ui_lab::{self as common,Lab,Kind,FILTERS};
use iced::{Element,Length,Theme,Task};
use iced::widget::{button,column,container,image,row,scrollable,text,text_input,Column};
struct App{lab:Lab,images:Vec<image::Handle>}
#[derive(Debug,Clone)]enum Message{Query(String),Filter(usize),Select(usize),Page(i32),Theme}
impl App{
 fn new()->Self{Self{lab:Lab::new(),images:(0..8).map(|i|image::Handle::from_rgba(common::THUMB_W as u32,common::THUMB_H as u32,common::pixels(i))).collect()}}
 fn update(&mut self,msg:Message){match msg{Message::Query(q)=>{self.lab.query=q;self.lab.refresh();},Message::Filter(f)=>{self.lab.filter=f;self.lab.refresh();},Message::Select(i)=>self.lab.selected=Some(i),Message::Page(d)=>self.lab.go(d),Message::Theme=>self.lab.dark=!self.lab.dark}}
 fn theme(&self)->Theme{if self.lab.dark{Theme::Dark}else{Theme::Light}}
 fn view(&self)->Element<'_,Message>{
  let s=&self.lab;
  let header=row![text("Clipboard history").size(24).width(Length::Fill),button(if s.dark{"Light"}else{"Dark"}).on_press(Message::Theme)].spacing(10);
  let filters=row(FILTERS.iter().enumerate().map(|(i,v)|button(text(*v)).on_press(Message::Filter(i)).into())).spacing(8);
  let mut rows=Column::new().spacing(4);
  for &i in s.indices(){let e=&s.rows[i];
   let thumb:Element<'_,Message>=if e.kind==Kind::Image{image(self.images[e.image].clone()).width(52).height(40).into()}else{container(text(e.kind.name()).size(11)).width(52).height(40).center_x(52).center_y(40).into()};
   let label=column![text(&e.title).size(15),text(e.kind.name()).size(11)].spacing(3);
   let item=button(row![thumb,label].spacing(8).align_y(iced::Alignment::Center)).width(Length::Fill).height(54).on_press(Message::Select(i)).style(if s.selected==Some(i){button::primary}else{button::secondary});
   rows=rows.push(item);
  }
  let list=container(scrollable(rows).height(Length::Fill)).padding(6).width(390).height(Length::Fill).style(container::rounded_box);
  let mut preview=column![text(s.selected().map(|e|e.title.as_str()).unwrap_or("No matching entries")).size(20)].spacing(12);
  if let Some(e)=s.selected(){if e.kind==Kind::Image{preview=preview.push(image(self.images[e.image].clone()).width(Length::Fill).height(192));}preview=preview.push(scrollable(text(&e.body).size(15)));}
  let details=container(preview).padding(16).width(Length::Fill).height(Length::Fill).style(container::rounded_box);
  let footer=row![text(s.status()).size(13).width(Length::Fill),button("Previous").on_press(Message::Page(-1)),button("Next").on_press(Message::Page(1))].spacing(8);
  container(column![header,text_input("Search history",&s.query).on_input(Message::Query),filters,row![list,details].spacing(12).height(Length::Fill),footer].spacing(10)).padding(20).width(Length::Fill).height(Length::Fill).into()
 }
}
fn main()->iced::Result{if !common::allowed(){std::process::exit(2);}iced::application(common::TITLE,App::update,App::view).theme(App::theme).window_size((900.0,600.0)).run_with(||(App::new(),Task::none()))}
