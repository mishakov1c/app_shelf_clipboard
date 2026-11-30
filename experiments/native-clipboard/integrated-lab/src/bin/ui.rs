use clipboard_integrated_lab::{self as storage,Store,Row,Detail};
use iced::{Element,Length,Theme,Task};
use iced::widget::{button,column,container,image,row,scrollable,text,text_input,Column};
use std::{io::{Read,Write},path::{Path,PathBuf},time::Duration,sync::{mpsc,Mutex,OnceLock}};
static HOTKEY_RX:OnceLock<Mutex<mpsc::Receiver<(bool,u32)>>>=OnceLock::new();
const HOTKEYS:[u32;5]=[0,0x56,0x42,0x4a,0x48];
#[derive(Clone,serde::Serialize,serde::Deserialize)]struct Preferences{dark:bool,preview:bool,width:f32,height:f32}
fn prefs_name(settings:bool,quick:bool)->&'static str{if settings{"settings.json"}else if quick{"quick.json"}else{"manager.json"}}
fn preferences(path:&Path,settings:bool,quick:bool)->Preferences{let default=Preferences{dark:true,preview:true,width:if quick{460.0}else{900.0},height:if quick{500.0}else{600.0}};storage::preferences::load::<Preferences>(path,prefs_name(settings,quick)).filter(|p|p.width.is_finite()&&p.height.is_finite()&&(340.0..=2400.0).contains(&p.width)&&(300.0..=1600.0).contains(&p.height)).unwrap_or(default)}
const PAGE:usize=100;
struct App{path:PathBuf,en:bool,settings:bool,quick:bool,dark:bool,query:String,filter:usize,page:usize,rows:Vec<Row>,selected:Option<i64>,detail:Option<Detail>,preview:Option<image::Handle>,thumbs:std::collections::HashMap<i64,image::Handle>,error:String,confirm:Option<Confirm>,formats:Vec<String>,chosen:Option<String>,show_preview:bool,watch:Option<Store>,revision:i64,prefs:Preferences,dirty:bool,notice:String,target:Option<storage::restore::PasteTarget>,hotkey:Option<u32>,hotkey_pending:bool}
#[derive(Debug,Clone,Copy)]enum Confirm{Delete([u8;32]),Clear(bool)}
#[derive(Debug,Clone)]enum Message{Query(String),Filter(usize),Select(i64),Page(i32),Theme,Refresh,Flag([u8;32],u8,bool),Ask(Confirm),Cancel,Apply,Format(String),TogglePreview,Close,Tick,Resized(iced::Size),Move(i32),Copy(bool),Export,Paste(bool),Hotkey(u32)}
impl App{
 fn new()->Self{
  let args:Vec<String>=std::env::args().collect();
  let path=PathBuf::from(std::env::var_os("APPSHELF_ICED_LAB_DB").expect("parent path"));let prefs=preferences(&path,args.iter().any(|s|s=="--settings"),args.iter().any(|s|s=="--quick"));
  let mut a=Self{path,en:args.iter().any(|s|s=="--en"),settings:args.iter().any(|s|s=="--settings"),quick:args.iter().any(|s|s=="--quick"),dark:prefs.dark,query:String::new(),filter:0,page:0,rows:Vec::new(),selected:None,detail:None,preview:None,thumbs:Default::default(),error:String::new(),confirm:None,formats:Vec::new(),chosen:None,show_preview:prefs.preview,watch:None,revision:-1,prefs,dirty:false,notice:String::new(),target:std::env::var("APPSHELF_LAB_PASTE_TARGET").ok().and_then(|s|serde_json::from_str(&s).ok()),hotkey:std::env::var("APPSHELF_LAB_HOTKEY_UI").ok().and_then(|s|s.parse::<u32>().ok()).filter(|k|HOTKEYS.contains(k)),hotkey_pending:false};
  a.check_revision();a.reload();a
 }
 fn t<'a>(&self,ru:&'a str,en:&'a str)->&'a str{if self.en{en}else{ru}}
 fn title(&self)->String{if self.settings{self.t("ClipboardPlugin — Настройки","ClipboardPlugin — Settings").into()}else if self.quick{self.t("Буфер обмена — Быстрый доступ","Clipboard — Quick access").into()}else{format!("{} ({})",self.t("AppShelf — Буфер обмена","AppShelf — Clipboard"),self.rows.len())}}
 fn pages(&self)->usize{self.rows.len().div_ceil(PAGE).max(1)}
 fn range(&self)->std::ops::Range<usize>{let from=(self.page*PAGE).min(self.rows.len());from..(from+PAGE).min(self.rows.len())}
 fn check_revision(&mut self)->bool{
  if self.watch.is_none(){match Store::readonly(&self.path){Ok(Some(s))=>{self.watch=Some(s);self.revision=-1;},_=>return false}}
  if let Some(s)=&self.watch{if let Ok(r)=s.revision(){if r!=self.revision{self.revision=r;return true;}}}
  false
 }
 fn refresh_preserving(&mut self){
  let key=self.selected_key();let chosen=self.chosen.clone();self.reload();
  if let Some(index)=key.and_then(|k|self.rows.iter().position(|r|r.key==k)){self.page=index/PAGE;self.load_page();self.select(Some(self.rows[index].id));if let Some(f)=chosen.filter(|f|self.formats.contains(f)){self.choose(f);}}
 }
 fn persist(&mut self){
  if !self.dirty{return;}
  // Resizing a passive, empty window must not create a data directory.
  if !self.path.parent().is_some_and(|p|p.exists()){return;}
  self.prefs.dark=self.dark;self.prefs.preview=self.show_preview;
  match storage::preferences::save(&self.path,prefs_name(self.settings,self.quick),&self.prefs){Ok(())=>self.dirty=false,Err(e)=>{self.error=e;self.dirty=false;}}
 }
 fn paste(&mut self,plain:bool)->bool{
  if !self.quick{return false;}
  let Some(target)=self.target.take()else{self.error=self.t("Исходное поле недоступно","Original field unavailable").into();return false;};
  let Some(key)=self.selected_key()else{return false;};
  match Store::readonly(&self.path).and_then(|s|s.ok_or("no database".into())).and_then(|s|s.parts(&key)).and_then(|p|storage::restore::quick_paste(&p,plain,target)){
   Ok(())=>true,Err(e)=>{self.error=e;false}
  }
 }
 fn set_hotkey(&mut self,key:u32){
  if !self.settings||self.hotkey.is_none()||self.hotkey_pending||!HOTKEYS.contains(&key){return;}
  self.error.clear();self.notice.clear();
  let mut out=std::io::stdout().lock();
  match out.write_all(&key.to_le_bytes()).and_then(|_|out.flush()){Ok(())=>self.hotkey_pending=true,Err(_)=>self.error=self.t("Связь с хостом потеряна","Host connection lost").into()}
 }
 fn read_hotkey_reply(&mut self){
  if !self.hotkey_pending{return;}
  if let Some((ok,key))=HOTKEY_RX.get().and_then(|r|r.lock().ok()?.try_recv().ok()){
   self.hotkey_pending=false;self.hotkey=Some(key);
   if ok{self.notice=self.t("Сочетание сохранено","Shortcut saved").into();}
   else{self.error=self.t("Сочетание занято или не удалось сохранить настройку","Shortcut unavailable or settings write failed").into();}
  }
 }
 fn copy(&mut self,plain:bool){
  self.notice.clear();
  if let Some(key)=self.selected_key(){
   match Store::readonly(&self.path).and_then(|s|s.ok_or("no database".into())).and_then(|s|s.parts(&key)).and_then(|p|storage::restore::ui_copy(&p,plain)){
    Ok(())=>self.notice=self.t("Скопировано в тестовый буфер","Copied to test clipboard").into(),Err(e)=>self.error=e
   }
  }
 }
 fn export(&mut self){
  if let (Some(k),Some(f))=(self.selected_key(),self.chosen.as_deref()){
   match Store::readonly(&self.path).and_then(|s|s.ok_or("no database".into())).and_then(|s|s.export_png(&self.path,&k,f)){
    Ok(name)=>self.notice=format!("{}: {}",self.t("PNG сохранён в тестовой папке","PNG saved in test folder"),name),Err(e)=>self.error=e
   }
  }
 }
 fn reload(&mut self){
  self.error.clear();self.page=0;self.rows.clear();self.selected=None;self.detail=None;self.preview=None;self.thumbs.clear();
  match Store::readonly(&self.path){
   Ok(Some(s))=>match s.rows(&self.query,self.filter){Ok(rows)=>self.rows=rows,Err(e)=>self.error=e},
   Ok(None)=>{},Err(e)=>self.error=e
  }
  if self.quick{self.rows.truncate(PAGE);}
  self.load_page();
 }
 fn load_page(&mut self){
  self.thumbs.clear();
  if let Ok(Some(s))=Store::readonly(&self.path){
   for i in self.range(){let r=&self.rows[i];if !self.quick&&self.show_preview&&r.formats&8!=0{if let Ok(d)=s.detail_key(&r.key){if let Some(rgba)=d.rgba{self.thumbs.insert(r.id,image::Handle::from_rgba(storage::THUMB_WIDTH,storage::THUMB_HEIGHT,rgba));}}}}
  }
  self.select(self.rows.get(self.page*PAGE).map(|r|r.id));
 }
 fn select(&mut self,id:Option<i64>){
  self.selected=id;self.detail=None;self.preview=None;self.formats.clear();self.chosen=None;self.confirm=None;
  if self.quick||!self.show_preview{return;}
  if let Some(key)=self.selected_key(){
   match Store::readonly(&self.path).and_then(|s|s.ok_or("no database".into())).and_then(|s|s.part_names(&key)){
    Ok(names)=>{self.formats=names;let preferred=["unicode","files","png","dibv5","dib","html","rtf"].iter().find(|p|self.formats.iter().any(|f|f==**p)).map(|p|p.to_string());if let Some(p)=preferred{self.choose(p);}},
    Err(e)=>self.error=e
   }
  }
 }
 fn selected_key(&self)->Option<[u8;32]>{self.selected.and_then(|id|self.rows.iter().find(|r|r.id==id).map(|r|r.key))}
 fn choose(&mut self,format:String){
  self.detail=None;self.preview=None;
  if let Some(key)=self.selected_key(){
   match Store::readonly(&self.path).and_then(|s|s.ok_or("no database".into())).and_then(|s|s.detail_part(&key,&format)){
    Ok(d)=>{self.chosen=Some(format);self.preview=d.rgba.as_ref().map(|rgba|image::Handle::from_rgba(storage::THUMB_WIDTH,storage::THUMB_HEIGHT,rgba.clone()));self.detail=Some(d);},
    Err(e)=>self.error=e
   }
  }
 }
 fn update(&mut self,m:Message)->Task<Message>{
  match m{
   Message::Query(q)=>{self.query=q.chars().take(256).collect();self.reload();},Message::Filter(f)=>{self.filter=f;self.reload();},Message::Select(id)=>self.select(Some(id)),
   Message::Page(d)=>{self.page=(self.page as i32+d).clamp(0,self.pages() as i32-1) as usize;self.load_page();},
   Message::Theme=>{self.dark=!self.dark;self.dirty=true;self.persist();},Message::Refresh=>self.refresh_preserving(),
   Message::Flag(k,a,v)=>{self.confirm=None;self.modify(k,a,v);},
   Message::Ask(c)=>self.confirm=Some(c),Message::Cancel=>self.confirm=None,
   Message::Apply=>{if let Some(c)=self.confirm.take(){match c{Confirm::Delete(k)=>self.modify(k,2,false),Confirm::Clear(all)=>self.modify([0;32],if all{4}else{3},false)}}},
   Message::Format(f)=>self.choose(f),Message::TogglePreview=>{self.show_preview=!self.show_preview;self.dirty=true;self.persist();self.load_page();},
   Message::Tick=>{self.persist();self.read_hotkey_reply();if self.confirm.is_none()&&self.check_revision(){self.refresh_preserving();}},
   Message::Resized(s)=>{if (340.0..=2400.0).contains(&s.width)&&(300.0..=1600.0).contains(&s.height)&&(self.prefs.width!=s.width||self.prefs.height!=s.height){self.prefs.width=s.width;self.prefs.height=s.height;self.dirty=true;}},
   Message::Move(d)=>{if self.quick&&!self.rows.is_empty(){let i=self.selected.and_then(|id|self.rows.iter().position(|r|r.id==id)).unwrap_or(0);let next=(i as i32+d).clamp(0,self.rows.len() as i32-1) as usize;self.select(Some(self.rows[next].id));}},
   Message::Copy(plain)=>self.copy(plain),Message::Export=>self.export(),Message::Hotkey(key)=>self.set_hotkey(key),
   Message::Paste(plain)=>{if self.quick&&self.target.is_some()&&self.paste(plain){self.persist();return iced::window::get_latest().and_then(iced::window::close);}},
   Message::Close=>{self.persist();return iced::window::get_latest().and_then(iced::window::close);},
  }
  Task::none()
 }
 fn modify(&mut self,key:[u8;32],action:u8,value:bool){
  let previous=self.selected_key();
  match Store::modify(&self.path,&key,action,value){
   Ok(())=>{self.reload();if let Some(index)=previous.and_then(|k|self.rows.iter().position(|r|r.key==k)){self.page=index/PAGE;self.load_page();self.select(Some(self.rows[index].id));}},
   Err(e)=>self.error=e
  }
 }
 fn theme(&self)->Theme{if self.dark{Theme::Dark}else{Theme::Light}}
 fn kind<'a>(&self,k:&'a str)->&'a str{match k{"text"=>self.t("Текст","Text"),"image"=>self.t("Изображение","Image"),"files"=>self.t("Файлы","Files"),_=>k}}
 fn view(&self)->Element<'_,Message>{
  let theme=button(if self.dark{self.t("Светлая","Light")}else{self.t("Тёмная","Dark")}).on_press(Message::Theme);
  let refresh=button(self.t("Обновить","Refresh")).on_press(Message::Refresh);
  if self.settings{
   let names=[self.t("Отключено","Disabled"),"Ctrl+Shift+V","Ctrl+Shift+B","Ctrl+Shift+J","Ctrl+Shift+H"];
   let mut body=column![row![text(self.t("Настройки буфера обмена","Clipboard settings")).size(24).width(Length::Fill),theme],text(self.t("Экспериментальный режим. Только тестовые данные.","Experiment. Synthetic data only.")).size(17),text(format!("{}: {}",self.t("Записей","Entries"),self.rows.len())),refresh,text(self.t("Горячая клавиша быстрого доступа","Quick access shortcut"))].spacing(16);
   if let Some(key)=self.hotkey{
    let current=names[HOTKEYS.iter().position(|k|*k==key).unwrap_or(0)];
    if self.hotkey_pending{body=body.push(text(self.t("Применение…","Applying…")));}else{body=body.push(iced::widget::pick_list(names.to_vec(),Some(current),move |label|Message::Hotkey(HOTKEYS[names.iter().position(|v|*v==label).unwrap_or(0)])));}
   }else{body=body.push(text(self.t("Настройка недоступна вне тестового стенда","Unavailable outside the test harness")));}
   body=body.push(text(&self.notice)).push(text(&self.error));
   return container(body).padding(20).width(Length::Fill).height(Length::Fill).into();
  }
  if self.quick{
   let mut items=Column::new().spacing(5);
   for r in &self.rows{
    items=items.push(button(column![text(&r.title).size(15),text(&r.source).size(11)].spacing(3)).width(Length::Fill).on_press(Message::Select(r.id)).style(if self.selected==Some(r.id){button::primary}else{button::secondary}));
   }
   return container(column![row![text(self.t("Быстрый доступ","Quick access")).size(22).width(Length::Fill),refresh],text_input(self.t("Поиск в истории","Search history"),&self.query).on_input(Message::Query),scrollable(items).height(Length::Fill),text(if self.target.is_some(){self.t("Ctrl+Enter — вставить, Ctrl+Shift+Enter — только текст","Ctrl+Enter — paste, Ctrl+Shift+Enter — plain text")}else{self.t("До 100 записей · тестовое копирование","Up to 100 entries · test copy")}).size(12),row![button(self.t("Вставить","Paste")).on_press_maybe((self.target.is_some()&&self.selected_key().is_some()).then_some(Message::Paste(false))),button(self.t("Вставить текст","Paste text")).on_press_maybe((self.target.is_some()&&self.selected_key().is_some()).then_some(Message::Paste(true)))].spacing(6),text(&self.notice).size(12),text(&self.error).size(12),row![button(self.t("Копировать","Copy")).on_press_maybe(self.selected_key().map(|_|Message::Copy(false))),button(self.t("Только текст","Plain text")).on_press_maybe(self.selected_key().map(|_|Message::Copy(true))),button(self.t("Закрыть","Close")).on_press(Message::Close)].spacing(6)].spacing(10)).padding(14).width(Length::Fill).height(Length::Fill).into();
  }
  let header=row![text(self.t("История буфера","Clipboard history")).size(24).width(Length::Fill),refresh,theme,button(if self.show_preview{self.t("Скрыть просмотр","Hide preview")}else{self.t("Показать просмотр","Show preview")}).on_press(Message::TogglePreview)].spacing(8);
  let names=[self.t("Всё","All"),self.t("Текст","Text"),self.t("Изображения","Images"),self.t("Файлы","Files"),self.t("Избранное","Favorites"),self.t("Закреплённые","Pinned"),self.t("Ссылки","Links"),"HTML","RTF"];
  let filters=iced::widget::pick_list(names.to_vec(),Some(names[self.filter]),move |label|Message::Filter(names.iter().position(|s|*s==label).unwrap_or(0)));
  let mut rows=Column::new().spacing(4);
  for i in self.range(){let r=&self.rows[i];
   let thumb:Element<'_,Message>=if let Some(handle)=self.thumbs.get(&r.id){image(handle.clone()).width(52).height(40).into()}else{container(text(self.kind(&r.kind)).size(11)).width(52).height(40).center_x(52).center_y(40).into()};
   let label=column![text(&r.title).size(14),text(format!("{}{}{}",self.kind(&r.kind),if r.pinned{self.t("  • Закреплено","  • Pinned")}else{""},if r.favorite{"  ★"}else{""})).size(11)].spacing(3);
   rows=rows.push(button(row![thumb,label].spacing(8).align_y(iced::Alignment::Center)).width(Length::Fill).height(54).on_press(Message::Select(r.id)).style(if self.selected==Some(r.id){button::primary}else{button::secondary}));
  }
  let list=container(scrollable(rows).height(Length::Fill)).padding(6).width(if self.show_preview{Length::Fixed(390.0)}else{Length::Fill}).height(Length::Fill).style(container::rounded_box);
  let mut preview=column![text(self.t("Предпросмотр","Preview")).size(20)].spacing(12);
  if let Some(r)=self.selected.and_then(|id|self.rows.iter().find(|r|r.id==id)){
   preview=preview.push(row![button(if r.pinned{self.t("Открепить","Unpin")}else{self.t("Закрепить","Pin")}).on_press(Message::Flag(r.key,0,!r.pinned)),
    button(if r.favorite{self.t("Убрать ★","Remove ★")}else{self.t("В избранное","Favorite")}).on_press(Message::Flag(r.key,1,!r.favorite)),
    button(self.t("Удалить","Delete")).on_press(Message::Ask(Confirm::Delete(r.key)))].spacing(6));
  }
  if let Some(c)=self.confirm{
   let prompt=match c{Confirm::Delete(_)=>self.t("Удалить выбранную запись?","Delete selected entry?"),Confirm::Clear(false)=>self.t("Удалить незакреплённые записи?","Delete unpinned entries?"),Confirm::Clear(true)=>self.t("Удалить ВСЮ историю, включая закреплённые?","Delete ALL history, including pinned entries?")};
   preview=preview.push(text(prompt));
   preview=preview.push(row![button(self.t("Подтвердить","Confirm")).on_press(Message::Apply),button(self.t("Отмена","Cancel")).on_press(Message::Cancel)].spacing(8));
  }else{preview=preview.push(row![button(self.t("Очистить незакреплённые","Clear unpinned")).on_press(Message::Ask(Confirm::Clear(false))),button(self.t("Очистить всё","Clear all")).on_press(Message::Ask(Confirm::Clear(true)))].spacing(6));}
  if let Some(r)=self.selected.and_then(|id|self.rows.iter().find(|r|r.id==id)){
   preview=preview.push(text(format!("{} · {} {}",r.source,r.bytes,self.t("байт","bytes"))).size(12));
  }
  if !self.formats.is_empty(){preview=preview.push(iced::widget::pick_list(self.formats.clone(),self.chosen.clone(),Message::Format));}
  if self.selected_key().is_some(){preview=preview.push(row![button(self.t("Копировать","Copy")).on_press(Message::Copy(false)),button(self.t("Только текст","Plain text")).on_press(Message::Copy(true))].spacing(6));}
  if let Some(handle)=&self.preview{preview=preview.push(image(handle.clone()).width(Length::Fill).height(192));preview=preview.push(button(self.t("Сохранить PNG","Save PNG")).on_press(Message::Export));}
  if !self.notice.is_empty(){preview=preview.push(text(&self.notice).size(12));}
  if let Some(d)=&self.detail{preview=preview.push(scrollable(text(&d.body).size(15)));}else{preview=preview.push(text(self.t("Нет записей","No entries")));}
  if !self.error.is_empty(){preview=preview.push(text(&self.error));}
  let details=container(preview).padding(16).width(Length::Fill).height(Length::Fill).style(container::rounded_box);
  let footer=row![text(format!("{}: {} | {}: {}/{}",self.t("Записей","Entries"),self.rows.len(),self.t("Страница","Page"),self.page+1,self.pages())).size(13).width(Length::Fill),button(self.t("Назад","Previous")).on_press(Message::Page(-1)),button(self.t("Далее","Next")).on_press(Message::Page(1))].spacing(8);
  let main:Element<'_,Message>=if self.show_preview{row![list,details].spacing(12).height(Length::Fill).into()}else{list.into()};
  container(column![header,row![text_input(self.t("Поиск","Search history"),&self.query).on_input(Message::Query),filters].spacing(8),main,footer].spacing(10)).padding(20).width(Length::Fill).height(Length::Fill).into()
 }
}
fn main()->iced::Result{
 if !storage::allowed(){std::process::exit(2);}
 let path=PathBuf::from(std::env::var_os("APPSHELF_ICED_LAB_DB").expect("parent path"));
 if !storage::lab_data_path(&path){std::process::exit(2);}
 // An inherited anonymous pipe is held open by the parent; EOF also ends UI on parent crash.
 if std::env::var_os("APPSHELF_LAB_HOTKEY_UI").is_some(){
  let (tx,rx)=mpsc::channel();let _=HOTKEY_RX.set(Mutex::new(rx));
  std::thread::spawn(move||{let mut input=std::io::stdin().lock();let mut b=[0u8;8];while input.read_exact(&mut b).is_ok(){
   let ok=u32::from_le_bytes(b[..4].try_into().unwrap())==1;let key=u32::from_le_bytes(b[4..].try_into().unwrap());if tx.send((ok,key)).is_err(){break;}
  }std::process::exit(0);});
 }else{std::thread::spawn(||{let mut input=std::io::stdin().lock();let mut b=[0u8;1];let _=input.read(&mut b);std::process::exit(0);});}
 let quick=std::env::args().any(|s|s=="--quick");let settings=std::env::args().any(|s|s=="--settings");let prefs=preferences(&path,settings,quick);
 iced::application(App::title,App::update,App::view).theme(App::theme)
  .window_size((prefs.width,prefs.height))
  .subscription(|_|iced::Subscription::batch([
   iced::time::every(Duration::from_secs(2)).map(|_|Message::Tick),
   iced::window::resize_events().map(|(_,s)|Message::Resized(s)),
   iced::event::listen_with(|event,_,_|match event{
    iced::Event::Keyboard(iced::keyboard::Event::KeyPressed{key:iced::keyboard::Key::Named(iced::keyboard::key::Named::Enter),modifiers,..}) if modifiers.control()=>Some(Message::Paste(modifiers.shift())),_=>None
   }),
   iced::keyboard::on_key_press(|key,_|match key{
    iced::keyboard::Key::Named(iced::keyboard::key::Named::Escape)=>Some(Message::Close),
    iced::keyboard::Key::Named(iced::keyboard::key::Named::ArrowDown)=>Some(Message::Move(1)),
    iced::keyboard::Key::Named(iced::keyboard::key::Named::ArrowUp)=>Some(Message::Move(-1)),
    _=>None
   })
  ]))
  .run_with(||(App::new(),Task::none()))
}
