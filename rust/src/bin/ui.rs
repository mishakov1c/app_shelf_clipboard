use clipboard_integrated_lab::{self as storage,Store,Row,Detail};
use iced::{Element,Length,Theme,Task,Color,Background,Border};
use iced::widget::{button as button_widget,column,container,image,row,scrollable,text,text_input,Column,pane_grid,tooltip};
use std::{io::{Read,Write},path::{Path,PathBuf},time::Duration,sync::{mpsc,Mutex,OnceLock}};
type DiagnosticReply=(storage::diagnostics::Diagnostics,bool,bool);
static HOTKEY_RX:OnceLock<Mutex<mpsc::Receiver<(u32,u32,Option<DiagnosticReply>)>>>=OnceLock::new();
thread_local!{static VIEWER_SELECTION:std::cell::RefCell<Option<([u8;32],String)>>=const{std::cell::RefCell::new(None)};}
const HOTKEYS:[u32;5]=[0,0x56,0x42,0x4a,0x48];
#[derive(Clone,serde::Serialize,serde::Deserialize)]struct Preferences{dark:bool,preview:bool,width:f32,height:f32,#[serde(default="split_default")]split:f32,#[serde(default)]monospace:bool,#[serde(default,skip_serializing_if="Option::is_none")]manual_cleanup_days:Option<u8>}
// Presentation only: keep original clipboard bytes/line endings for copying and restore.
// Avoid passing tabs and CR to Iced's glyph layout. Tab stops are every four characters.
fn preview_text(body:&str)->std::borrow::Cow<'_,str>{
 use std::borrow::Cow;
 if !body.contains(['\t','\r']){return Cow::Borrowed(body);}
 let mut out=String::with_capacity(body.len());
 let mut chars=body.chars().peekable();let mut col=0usize;
 while let Some(ch)=chars.next(){
  match ch{
   '\r'=>{if chars.peek()==Some(&'\n'){chars.next();}out.push('\n');col=0;},
   '\n'=>{out.push('\n');col=0;},
   '\t'=>{let spaces=4-col%4;for _ in 0..spaces{out.push(' ');}col+=spaces;},
   c=>{out.push(c);col+=1;}
  }
 }
 Cow::Owned(out)
}
fn split_default()->f32{0.40}
fn panes(ratio:f32)->pane_grid::State<bool>{pane_grid::State::with_configuration(pane_grid::Configuration::Split{axis:pane_grid::Axis::Vertical,ratio:ratio.clamp(0.28,0.72),a:Box::new(pane_grid::Configuration::Pane(false)),b:Box::new(pane_grid::Configuration::Pane(true))})}
fn prefs_name(settings:bool,quick:bool)->&'static str{if settings{"settings.json"}else if quick{"quick.json"}else{"manager.json"}}
fn preferences(path:&Path,settings:bool,quick:bool)->Preferences{let default=Preferences{dark:true,preview:true,width:if settings{650.0}else if quick{460.0}else{900.0},height:if settings{380.0}else if quick{500.0}else{600.0},split:split_default(),monospace:false,manual_cleanup_days:None};storage::preferences::load::<Preferences>(path,prefs_name(settings,quick)).filter(|p|p.width.is_finite()&&p.height.is_finite()&&p.split.is_finite()&&(0.28..=0.72).contains(&p.split)&&(340.0..=2400.0).contains(&p.width)&&(300.0..=1600.0).contains(&p.height)).unwrap_or(default)}
fn settings_scroll_id()->scrollable::Id{scrollable::Id::new("settings-body")}
fn settings_top()->Task<Message>{scrollable::scroll_to(settings_scroll_id(),scrollable::AbsoluteOffset::default())}
const PAGE:usize=100;
#[path="ui/history_thumbnails.rs"]mod history_thumbnails;
#[path="ui/manual_cleanup.rs"]mod manual_cleanup;
fn color(r:u8,g:u8,b:u8)->Color{Color::from_rgb8(r,g,b)}
fn app_theme()->Theme{
 Theme::custom("AppShelf dark".into(),iced::theme::Palette{
  background:color(16,22,34),text:color(225,234,249),primary:color(130,177,250),success:color(110,195,155),danger:color(226,112,123)
 })
}
fn normal_button(t:&Theme,status:button_widget::Status)->button_widget::Style{
 use button_widget::Status::*;
 let mut s=button_widget::secondary(t,status);
 s.background=Some(Background::Color(match status{Active=>color(36,49,69),Hovered=>color(48,65,90),Pressed=>color(29,41,59),Disabled=>color(26,36,51)}));
 s.text_color=if matches!(status,Disabled){color(119,134,155)}else{color(225,234,249)};
 s.border=Border{radius:9.0.into(),width:1.0,color:color(56,73,99)};s
}
fn selected_button(t:&Theme,status:button_widget::Status)->button_widget::Style{
 let mut s=normal_button(t,status);
 if !matches!(status,button_widget::Status::Disabled){
  s.background=Some(Background::Color(if matches!(status,button_widget::Status::Hovered){color(53,83,126)}else{color(42,65,102)}));
  s.border.color=color(113,159,230);
 }
 s
}
// A low-contrast list surface, not a second set of controls. The active
// row keeps the same contrast and outline as the other selected buttons.
fn history_button(t:&Theme,status:button_widget::Status)->button_widget::Style{
 let mut s=normal_button(t,status);
 if matches!(status,button_widget::Status::Active){s.background=Some(Background::Color(color(30,42,60)));}
 s.border=Border{radius:6.0.into(),..Default::default()};s
}
fn history_selected(t:&Theme,status:button_widget::Status)->button_widget::Style{
 let mut s=selected_button(t,status);s.border.radius=6.0.into();s
}
fn history_rail()->scrollable::Direction{
 scrollable::Direction::Vertical(scrollable::Scrollbar::new().width(8).scroller_width(8))
}
fn button<'a>(content:impl Into<Element<'a,Message>>)->button_widget::Button<'a,Message>{
 button_widget(content).padding([7,12]).style(normal_button)
}
// Geometry-defined icons, antialiased into 64px RGBA once per color.
// Handles are cached on the UI thread; no installed fonts or new dependencies.
#[derive(Clone,Copy,PartialEq,Eq,Hash,Debug)]
enum Icon{Pin,Star,Copy,Expand,More,Refresh,Panel,Settings,Close,Plus,Minus,Left,Right,Dot}
const ICON_NORMAL:[u8;3]=[225,234,249];
const ICON_BLUE:[u8;3]=[130,177,250];
const ICON_GOLD:[u8;3]=[244,194,85];
const ICON_MUTED:[u8;3]=[119,134,155];
fn icon_pixels(kind:Icon,rgb:[u8;3])->Vec<u8>{
 let mut segments:Vec<((f32,f32),(f32,f32))>=Vec::new();
 let mut dots:Vec<(f32,f32,f32)>=Vec::new();
 let mut path=|points:&[(f32,f32)]|{for pair in points.windows(2){segments.push((pair[0],pair[1]));}};
 match kind{
  Icon::Pin=>{path(&[(15.,3.),(21.,9.),(17.,9.),(14.,12.),(14.,16.),(8.,10.),(12.,10.),(15.,7.),(15.,3.)]);path(&[(11.,13.),(4.,20.)]);},
  Icon::Star=>{path(&[(12.,2.5),(15.,8.7),(22.,9.6),(17.,14.4),(18.2,21.5),(12.,18.1),(5.8,21.5),(7.,14.4),(2.,9.6),(9.,8.7),(12.,2.5)]);},
  Icon::Copy=>{path(&[(7.,7.),(19.,7.),(19.,21.),(7.,21.),(7.,7.)]);path(&[(15.,7.),(15.,3.),(3.,3.),(3.,17.),(7.,17.)]);},
  Icon::Expand=>{path(&[(3.,9.),(3.,3.),(9.,3.)]);path(&[(15.,3.),(21.,3.),(21.,9.)]);path(&[(21.,15.),(21.,21.),(15.,21.)]);path(&[(9.,21.),(3.,21.),(3.,15.)]);},
  Icon::More=>dots.extend([(5.,12.,1.7),(12.,12.,1.7),(19.,12.,1.7)]),
  Icon::Refresh=>{
   // Single clockwise arc. The open right edge stays legible at 18 px.
   path(&[
    (20.16,14.39),(19.36,16.25),(18.01,18.01),(16.25,19.36),(14.2,20.21),
    (12.,20.5),(9.8,20.21),(7.75,19.36),(5.99,18.01),(4.64,16.25),
    (3.79,14.2),(3.5,12.),(3.79,9.8),(4.64,7.75),(5.99,5.99),
    (7.75,4.64),(9.8,3.79),(12.,3.5),(14.2,3.79),(16.25,4.64),
    (18.01,5.99),(18.96,7.12),(20.4,9.2),
   ]);
   path(&[(20.4,3.6),(20.4,9.2),(14.8,9.2)]);
  },
  Icon::Panel=>{path(&[(3.,4.),(21.,4.),(21.,20.),(3.,20.),(3.,4.)]);path(&[(14.,4.),(14.,20.)]);},
  Icon::Settings=>{
   path(&[(10.,3.),(14.,3.),(15.,6.),(18.,6.),(21.,9.),(19.,12.),(21.,15.),(18.,18.),(15.,18.),(14.,21.),(10.,21.),(9.,18.),(6.,18.),(3.,15.),(5.,12.),(3.,9.),(6.,6.),(9.,6.),(10.,3.)]);
   path(&[(12.,8.),(15.,9.),(16.,12.),(15.,15.),(12.,16.),(9.,15.),(8.,12.),(9.,9.),(12.,8.)]);
  },
  Icon::Close=>{path(&[(5.,5.),(19.,19.)]);path(&[(19.,5.),(5.,19.)]);},
  Icon::Plus=>{path(&[(4.,12.),(20.,12.)]);path(&[(12.,4.),(12.,20.)]);},
  Icon::Minus=>path(&[(4.,12.),(20.,12.)]),
  Icon::Left=>path(&[(15.,5.),(8.,12.),(15.,19.)]),
  Icon::Right=>path(&[(9.,5.),(16.,12.),(9.,19.)]),
  Icon::Dot=>dots.push((12.,12.,6.)),
 }
 let mut rgba=vec![0u8;64*64*4];
 for y in 0..64{for x in 0..64{
  let px=(x as f32+0.5)*24./64.;let py=(y as f32+0.5)*24./64.;
  let mut distance=f32::INFINITY;
  for &((ax,ay),(bx,by)) in &segments{
   let (dx,dy)=(bx-ax,by-ay);let len=dx*dx+dy*dy;
   let t=(if len==0.{0.}else{((px-ax)*dx+(py-ay)*dy)/len}).clamp(0.,1.);
   distance=distance.min(((px-ax-t*dx).powi(2)+(py-ay-t*dy).powi(2)).sqrt()-0.9);
  }
  for &(cx,cy,r) in &dots{distance=distance.min(((px-cx).powi(2)+(py-cy).powi(2)).sqrt()-r);}
  let alpha=((0.5-distance/(24./64.)).clamp(0.,1.)*255.).round() as u8;
  let i=(y*64+x)*4;rgba[i..i+4].copy_from_slice(&[rgb[0],rgb[1],rgb[2],alpha]);
 }}
 rgba
}
thread_local!{static ICONS:std::cell::RefCell<std::collections::HashMap<(Icon,[u8;3]),image::Handle>>=Default::default();}
fn icon<'a>(kind:Icon,rgb:[u8;3],size:f32)->Element<'a,Message>{
 let handle=ICONS.with(|cache|cache.borrow_mut().entry((kind,rgb)).or_insert_with(||image::Handle::from_rgba(64,64,icon_pixels(kind,rgb))).clone());
 image(handle).width(size).height(size).into()
}
fn icon_action<'a>(kind:Icon,rgb:[u8;3],hint:&'a str,action:Option<Message>)->Element<'a,Message>{
 let rgb=if action.is_some(){rgb}else{ICON_MUTED};
 tooltip(button(icon(kind,rgb,18.)).padding([5,8]).on_press_maybe(action),container(text(hint).size(12)).padding(5).style(panel_style),tooltip::Position::Bottom).into()
}
fn icon_button<'a>(kind:Icon,hint:&'a str,action:Message)->Element<'a,Message>{icon_action(kind,ICON_NORMAL,hint,Some(action))}
fn panel_style(t:&Theme)->container::Style{
 let mut s=container::rounded_box(t);s.background=Some(Background::Color(color(23,32,48)));
 s.border=Border{radius:12.0.into(),width:1.0,color:color(49,65,88)};s
}
fn input_style(t:&Theme,status:text_input::Status)->text_input::Style{
 let mut s=text_input::default(t,status);s.background=Background::Color(color(20,29,44));s.border.radius=9.0.into();s
}
fn pick_style(t:&Theme,status:iced::widget::pick_list::Status)->iced::widget::pick_list::Style{
 let mut s=iced::widget::pick_list::default(t,status);s.background=Background::Color(color(36,49,69));s.border=Border{radius:9.0.into(),width:1.0,color:color(56,73,99)};s.text_color=color(225,234,249);s.placeholder_color=color(119,134,155);s.handle_color=color(130,177,250);s
}
fn pick_menu_style(_: &Theme)->iced::widget::overlay::menu::Style{
 iced::widget::overlay::menu::Style{
  background:Background::Color(color(23,32,48)),
  border:Border{radius:9.0.into(),width:1.0,color:color(56,73,99)},
  text_color:color(225,234,249),selected_text_color:color(225,234,249),
  selected_background:Background::Color(color(42,65,102))
 }
}
fn search_id()->iced::widget::text_input::Id{iced::widget::text_input::Id::new("history-search")}
fn exclusions_id()->iced::widget::text_input::Id{iced::widget::text_input::Id::new("privacy-exclusions")}
struct App{cleanup:Option<manual_cleanup::Review>,menu:Option<bool>,history_hotkey:Option<u32>,manager_link:bool,manager_pending:storage::manager_requests::Requests,quick_offset:f32,quick_height:f32,viewer:bool,viewer_key:Option<[u8;32]>,viewer_child:Option<std::process::Child>,image_click:Option<std::time::Instant>,zoom:Option<f32>,pan:bool,cursor:Option<iced::Point>,pan_offset:scrollable::AbsoluteOffset,pan_max:scrollable::AbsoluteOffset,panes:pane_grid::State<bool>,context:Option<i64>,last_click:Option<(i64,std::time::Instant)>,path:PathBuf,en:bool,settings:bool,quick:bool,query:String,filter:usize,page:usize,initial_total:Option<usize>,rows:Vec<Row>,selected:Option<i64>,detail:Option<Detail>,preview:Option<image::Handle>,thumbs:history_thumbnails::Thumbnails,error:String,confirm:Option<Confirm>,formats:Vec<String>,chosen:Option<String>,show_preview:bool,watch:Option<Store>,revision:i64,prefs:Preferences,dirty:bool,notice:String,target:Option<storage::restore::PasteTarget>,hotkey:Option<u32>,hotkey_pending:bool,recording:bool,record_pending:bool,record_fault:bool,exclusions:String,privacy_pending:bool,diagnostics_open:bool,diagnostics:Option<storage::diagnostics::Diagnostics>}
#[derive(Debug,Clone,Copy)]enum Confirm{Delete([u8;32]),Clear(bool)}
#[derive(Debug,Clone)]enum Message{
 CleanupDays(u8),PreviewCleanup,ApplyCleanup,
 #[cfg(not(feature="candidate"))]StartupFrame,
 HistoryViewport(f32,f32,f32),PollSettingsReply,Menu(bool),HistoryHotkey(u32),HistoryShortcut(u32),OpenSettings,QuickViewport(scrollable::Viewport),ImageClick,OpenViewer,ZoomFit,Zoom100,ZoomStep(f32),PanStart,PanEnd,Cursor(iced::Point),Viewport(scrollable::Viewport),QuickClick(i64),QuickCopy,QuickMove(i32),Enter(bool),Split(pane_grid::ResizeEvent),RowMenu(i64),DismissMenu,Query(String),Filter(usize),Select(i64),Page(i32),Refresh,Flag([u8;32],u8,bool),Ask(Confirm),Cancel,Apply,Format(String),TogglePreview,ToggleMonospace,Close,Tick,Resized(iced::Size),Move(i32),Copy(bool),Export,Paste(bool),Hotkey(u32),FocusSearch,PinSelected,FavoriteSelected,AskDelete,AskClear(bool),Escape,Shortcut(u32),Recording(bool),ToggleRecording,Exclusions(String),SaveExclusions,FocusExclusions,Diagnostics(bool),ToggleDiagnostics,SettingsTab(bool),SettingsPage(i8)}
impl App{
 fn new()->Self{
  let args:Vec<String>=std::env::args().collect();
  let path=PathBuf::from(std::env::var_os("APPSHELF_ICED_LAB_DB").expect("parent path"));
  let viewer=args.iter().any(|s|s=="--viewer");let mut a=Self::with_mode(path,args.iter().any(|s|s=="--en"),args.iter().any(|s|s=="--settings"),args.iter().any(|s|s=="--quick"),viewer);
  if viewer{a.viewer_key=std::env::var("APPSHELF_VIEWER_KEY").ok().and_then(|v|serde_json::from_str(&v).ok());let format=std::env::var("APPSHELF_VIEWER_FORMAT").ok().filter(|v|matches!(v.as_str(),"png"|"dib"|"dibv5"));if let Some(format)=format{a.choose(format);}if a.preview.is_none(){a.error=a.t("Изображение недоступно","Image unavailable").into();}}
  a
 }
 #[cfg(test)]fn with_path(path:PathBuf,en:bool,settings:bool,quick:bool)->Self{Self::with_mode(path,en,settings,quick,false)}
 fn with_mode(path:PathBuf,en:bool,settings:bool,quick:bool,viewer:bool)->Self{
  let mut prefs=preferences(&path,settings,quick);if viewer{prefs.width=1000.0;prefs.height=740.0;}
  let exclusions=if settings{storage::privacy::Policy::load(&path).map(|p|p.exclusions.join("; ")).unwrap_or_default()}else{String::new()};
  let mut a=Self{cleanup:None,menu:None,history_hotkey:std::env::var("APPSHELF_HISTORY_HOTKEY").ok().and_then(|s|s.parse::<u32>().ok()).filter(|k|HOTKEYS.contains(k)),manager_link:!viewer&&!settings&&!quick&&std::env::var_os("APPSHELF_UI_MANAGER").is_some(),manager_pending:Default::default(),quick_offset:0.0,quick_height:(prefs.height-160.0).max(60.0),viewer,viewer_key:None,viewer_child:None,image_click:None,zoom:None,pan:false,cursor:None,pan_offset:scrollable::AbsoluteOffset{x:0.0,y:0.0},pan_max:scrollable::AbsoluteOffset{x:0.0,y:0.0},panes:panes(prefs.split),context:None,last_click:None,path,en,settings,quick,query:String::new(),filter:0,page:0,initial_total:None,rows:Vec::new(),selected:None,detail:None,preview:None,thumbs:Default::default(),error:String::new(),confirm:None,formats:Vec::new(),chosen:None,show_preview:prefs.preview,watch:None,revision:-1,prefs,dirty:false,notice:String::new(),target:std::env::var("APPSHELF_LAB_PASTE_TARGET").ok().and_then(|s|serde_json::from_str(&s).ok()),hotkey:std::env::var("APPSHELF_LAB_HOTKEY_UI").ok().and_then(|s|s.parse::<u32>().ok()).filter(|k|HOTKEYS.contains(k)),hotkey_pending:false,recording:std::env::var("APPSHELF_LAB_RECORDING").as_deref()==Ok("1"),record_pending:false,record_fault:false,exclusions,privacy_pending:false,diagnostics_open:false,diagnostics:None};
  if !settings{
   #[cfg(not(feature="candidate"))]storage::lab_startup::mark("watch",0);
   a.check_revision();
   #[cfg(not(feature="candidate"))]storage::lab_startup::mark("watched",0);
   if !viewer{
    #[cfg(feature="candidate")] let initial=!quick;
    #[cfg(not(feature="candidate"))] let initial=!quick&&!storage::lab_startup::legacy_list();
    a.read_rows(initial);
   }
  }
  a
 }
 fn t<'a>(&self,ru:&'a str,en:&'a str)->&'a str{if self.en{en}else{ru}}
 fn title(&self)->String{if self.viewer{self.t("Буфер обмена — Просмотр изображения","Clipboard — Image viewer").into()}else if self.settings{self.t("ClipboardPlugin — Настройки","ClipboardPlugin — Settings").into()}else if self.quick{self.t("Буфер обмена — Быстрый доступ","Clipboard — Quick access").into()}else{format!("{} ({})",self.t("AppShelf — Буфер обмена","AppShelf — Clipboard"),self.cleanup.as_ref().map_or(self.row_count(),|r|r.plan.remove()+r.plan.keep()))}}
 fn row_count(&self)->usize{self.initial_total.unwrap_or(self.rows.len())}
 fn pages(&self)->usize{self.row_count().div_ceil(PAGE).max(1)}
 fn range(&self)->std::ops::Range<usize>{let from=(self.page*PAGE).min(self.rows.len());from..(from+PAGE).min(self.rows.len())}
 fn check_revision(&mut self)->bool{
  if self.settings{return false;}
  if self.watch.is_none(){match Store::readonly(&self.path){Ok(Some(s))=>{self.watch=Some(s);self.revision=-1;},_=>return false}}
  if let Some(s)=&self.watch{if let Ok(r)=s.revision(){if r!=self.revision{self.revision=r;return true;}}}
  false
 }
 fn refresh_preserving(&mut self){
  if self.settings{return;}
  let key=self.selected_key();let chosen=self.chosen.clone();self.reload();
  if let Some(index)=key.and_then(|k|self.rows.iter().position(|r|r.key==k)){self.page=index/PAGE;self.load_page();self.select(Some(self.rows[index].id));if let Some(f)=chosen.filter(|f|self.formats.contains(f)){self.choose(f);}}
 }
 fn persist(&mut self){
  if self.viewer||!self.dirty{return;}
  // Resizing a passive, empty window must not create a data directory.
  if !self.path.parent().is_some_and(|p|p.exists()){return;}
  self.prefs.dark=true;self.prefs.preview=self.show_preview;
  match storage::preferences::save(&self.path,prefs_name(self.settings,self.quick),&self.prefs){Ok(())=>self.dirty=false,Err(e)=>{self.error=e;self.dirty=false;}}
 }
 fn paste(&mut self,plain:bool)->bool{
  if !self.quick{return false;}
  let Some(key)=self.selected_key()else{return false;};
  let target=self.target.take();
  self.error.clear();self.notice.clear();
  let result=Store::readonly(&self.path).and_then(|s|s.ok_or("no database".into())).and_then(|s|s.parts(&key));
  if storage::CANDIDATE{
   match result.and_then(|p|storage::restore::paste_candidate(&p,plain,target)){
    Ok(storage::restore::PasteResult::Sent)=>true,
    Ok(storage::restore::PasteResult::Copied)=>{self.notice=self.t("Клип в буфере. Вставьте вручную (Ctrl+V).","Clip copied. Paste manually (Ctrl+V).").into();false},
    Err(e)=>{self.error=e;false}
   }
  }else if let Some(target)=target{
   match result.and_then(|p|storage::restore::quick_paste(&p,plain,target)){Ok(())=>true,Err(e)=>{self.error=e;false}}
  }else{self.copy(plain);false}
 }
 fn set_hotkey(&mut self,key:u32,history:bool){
  if !self.settings||self.hotkey.is_none()||history&&self.history_hotkey.is_none()||self.hotkey_pending||self.record_pending||self.privacy_pending||!HOTKEYS.contains(&key){return;}
  self.error.clear();self.notice.clear();
  let mut out=std::io::stdout().lock();
  let request=if history{0x200|key}else{key};
  match out.write_all(&request.to_le_bytes()).and_then(|_|out.flush()){Ok(())=>self.hotkey_pending=true,Err(_)=>self.error=self.t("Связь с хостом потеряна","Host connection lost").into()}
 }
 fn recording_request(&mut self,key:u32){
  if !self.settings||self.hotkey.is_none()||self.hotkey_pending||self.record_pending||self.privacy_pending{return;}
  let mut out=std::io::stdout().lock();
  match out.write_all(&key.to_le_bytes()).and_then(|_|out.flush()){Ok(())=>self.record_pending=true,Err(_)=>self.error=self.t("Связь с хостом потеряна","Host connection lost").into()}
 }
 fn save_exclusions(&mut self){
  if !self.settings||self.hotkey.is_none()||self.hotkey_pending||self.record_pending||self.privacy_pending{return;}
  self.error.clear();self.notice.clear();
  let names=self.exclusions.split(';').map(str::trim).filter(|s|!s.is_empty()).map(str::to_string).collect();
  let Ok(policy)=storage::privacy::Policy::checked(names)else{self.error=self.t("Укажите имена EXE через точку с запятой, не более 24.","Enter up to 24 EXE names separated by semicolons.").into();return;};
  let Ok(bytes)=serde_json::to_vec(&policy.exclusions)else{return;};
  if bytes.len()>4096{return;}
  let mut out=std::io::stdout().lock();
  match out.write_all(&0x103u32.to_le_bytes()).and_then(|_|out.write_all(&(bytes.len() as u32).to_le_bytes())).and_then(|_|out.write_all(&bytes)).and_then(|_|out.flush()){
   Ok(())=>self.privacy_pending=true,Err(_)=>self.error=self.t("Связь с хостом потеряна","Host connection lost").into()
  }
 }
 fn manager_send(&mut self,key:u32){
  if key==0x106{storage::window_focus::grant_host();}
  let mut out=std::io::stdout().lock();
  if out.write_all(&key.to_le_bytes()).and_then(|_|out.flush()).is_err(){
   self.manager_link=false;self.manager_pending.clear();self.error=self.t("Связь с хостом потеряна","Host connection lost").into();
  }
 }
 fn manager_request(&mut self,key:u32){
  if !self.manager_link{if key==0x106{self.error=self.t("Связь с хостом потеряна","Host connection lost").into();}return;}
  if let Some(key)=self.manager_pending.request(key){self.manager_send(key);}
 }
 fn read_hotkey_reply(&mut self){
  if let Some((tag,key,diagnostic))=HOTKEY_RX.get().and_then(|r|r.lock().ok()?.try_recv().ok()){
   if let Some(next)=self.apply_host_reply(tag,key,diagnostic){self.manager_send(next);}
  }
 }
 fn apply_host_reply(&mut self,tag:u32,key:u32,diagnostic:Option<DiagnosticReply>)->Option<u32>{
    if tag==7{self.recording=key&1!=0;self.record_fault=key&2!=0;}
    else if tag==8{if key==0{self.error=self.t("Не удалось открыть настройки","Cannot open settings").into();}}
   else if tag==6{self.record_pending=false;if let Some((d,on,fault))=diagnostic{self.diagnostics=Some(d);self.recording=on;self.record_fault=fault;}}
   else if tag==9||tag==10{
    self.hotkey_pending=false;self.history_hotkey=Some(key);
    if tag==9{self.notice=self.t("Сочетание истории сохранено","History shortcut saved").into();}else{self.error=self.t("Сочетание занято или не удалось сохранить настройку","Shortcut unavailable or settings write failed").into();}
   }else if tag<=1{
    self.hotkey_pending=false;self.hotkey=Some(key);
    if tag==1{self.notice=self.t("Сочетание сохранено","Shortcut saved").into();}
    else{self.error=self.t("Сочетание занято или не удалось сохранить настройку","Shortcut unavailable or settings write failed").into();}
   }else if tag<=3{
    self.record_pending=false;self.recording=key&1!=0;self.record_fault=key&2!=0;
    if tag==2{self.error=self.t("Не удалось включить запись. Проверьте настройки приватности.","Cannot change recording state. Check privacy settings and storage.").into();}
   }else if tag<=5{
    self.privacy_pending=false;
    if tag==5{
     if let Ok(p)=storage::privacy::Policy::load(&self.path){self.exclusions=p.exclusions.join("; ");}
     self.notice=self.t("Исключения сохранены","Exclusions saved").into();
    }else{self.error=self.t("Не удалось сохранить исключения","Cannot save exclusions").into();}
    }
  // Complete manager replies outside the settings/privacy branch.
  if matches!(tag,7|8){self.manager_pending.complete(tag)}else{None}
  }
 fn copy(&mut self,plain:bool){
  self.notice.clear();
  if let Some(key)=self.selected_key(){
   match Store::readonly(&self.path).and_then(|s|s.ok_or("no database".into())).and_then(|s|s.parts(&key)).and_then(|p|storage::restore::ui_copy(&p,plain)){
    Ok(())=>self.notice=if storage::CANDIDATE{self.t("Скопировано в буфер","Copied to clipboard")}else{self.t("Скопировано в тестовый буфер","Copied to test clipboard")}.into(),Err(e)=>self.error=e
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
 fn reload(&mut self){self.read_rows(false);}
 fn read_rows(&mut self,initial:bool){
  if self.settings{return;}
  self.initial_total=None;
  self.error.clear();self.page=0;self.rows.clear();self.selected=None;self.detail=None;self.preview=None;self.thumbs.clear();
  match Store::readonly(&self.path){
   Ok(Some(s)) if initial=>match s.first_page(PAGE){
    Ok((rows,total))=>{self.rows=rows;self.initial_total=Some(total);},
    Err(e)=>self.error=e,
   },
   Ok(Some(s))=>match s.rows(&self.query,self.filter){Ok(rows)=>self.rows=rows,Err(e)=>self.error=e},
   Ok(None)=>{},Err(e)=>self.error=e
  }
  #[cfg(not(feature="candidate"))]storage::lab_startup::mark("rows",self.row_count());
  if self.quick{self.rows.truncate(PAGE);}
  self.load_page();
 }
 // Defer reading older metadata until navigation needs it. A concurrent
 // insert or eviction must not turn a stale row index into another selection.
 fn ensure_rows(&mut self,index:usize)->bool{
  if index<self.rows.len()||self.row_count()<=self.rows.len(){return true;}
  let result=Store::readonly(&self.path).and_then(|s|match s{
   Some(db)=>db.rows("",0),None=>Ok(Vec::new())
  });
  match result{
   Ok(rows) if self.rows.iter().map(|r|(r.id,r.key)).eq(rows.iter().take(self.rows.len()).map(|r|(r.id,r.key)))=>{
    self.rows=rows;self.initial_total=None;true
   }
   Ok(_)=>{self.refresh_preserving();false}
   Err(e)=>{self.error=e;false}
  }
 }
 fn load_page(&mut self){
  self.thumbs.clear();
  let mut preselected=false;
  if let Ok(Some(s))=Store::readonly(&self.path){
   for i in self.range(){
    match s.list_format_names(&self.rows[i].key){
     Ok(names)=>self.rows[i].format_names=names,
     Err(_)=>{self.rows[i].format_names.clear();self.error=self.t("Не удалось получить форматы клипа","Could not read clip formats").into();}
    }
   }
   #[cfg(not(feature="candidate"))]
   if storage::lab_startup::enabled(){storage::lab_startup::mark("headers",self.range().filter(|&i|!self.rows[i].format_names.is_empty()).count());}
   if (self.quick||self.show_preview)&&!self.settings{
    let page=self.range();
    if self.initial_total.is_some()&&self.rows.first().is_some_and(|r|r.format_names==["png"]){
     self.select(Some(self.rows[0].id));
     preselected=true;
    }
    let png=if preselected&&self.chosen.as_deref()==Some("png"){self.preview.as_ref()}else{None};
    self.thumbs.prime(&s,&self.rows[page],self.quick,self.prefs.height,png);
   }
  }
  #[cfg(not(feature="candidate"))]storage::lab_startup::mark("thumbs",self.thumbs.len());
  if !preselected{self.select(self.rows.get(self.page*PAGE).map(|r|r.id));}
  #[cfg(not(feature="candidate"))]
  if storage::lab_startup::enabled(){
   let selected=match &self.detail{
    Some(d) if self.preview.is_some()=>d.image_size.map_or(0,|(w,h)|w as usize*h as usize),
    Some(d) if !d.body.is_empty()=>1,
    _=>0,
   };
   storage::lab_startup::mark("selected",selected);
  }
 }
 fn select(&mut self,id:Option<i64>){
  self.menu=None;self.image_click=None;self.context=None;self.selected=id;self.detail=None;self.preview=None;self.formats.clear();self.chosen=None;self.confirm=None;
  if self.settings||(!self.quick&&!self.show_preview){return;}
  if self.quick&&!self.rows.iter().any(|r|Some(r.id)==id&&r.formats&8!=0){return;}
  if let Some(key)=self.selected_key(){
   match Store::readonly(&self.path).and_then(|s|s.ok_or("no database".into())).and_then(|s|s.part_names(&key)){
    Ok(mut names)=>{storage::format_labels::sort(&mut names);self.formats=names;let order:&[&str]=if self.quick{&["png","dibv5","dib"]}else{&storage::format_labels::ORDER};let preferred=order.iter().find(|p|self.formats.iter().any(|f|f==**p)).map(|p|p.to_string());if let Some(p)=preferred{self.choose(p);}},
    Err(e)=>self.error=e
   }
  }
 }
 fn selected_key(&self)->Option<[u8;32]>{if self.viewer{return self.viewer_key;}self.selected.and_then(|id|self.rows.iter().find(|r|r.id==id).map(|r|r.key))}
 fn choose(&mut self,format:String){
  self.detail=None;self.preview=None;
  if let Some(key)=self.selected_key(){
   match Store::readonly(&self.path).and_then(|s|s.ok_or("no database".into())).and_then(|s|s.detail_part(&key,&format)){
    Ok(mut d)=>{self.chosen=Some(format);self.preview=d.rgba.take().zip(d.image_size).map(|(rgba,(w,h))|image::Handle::from_rgba(w,h,rgba));self.detail=Some(d);},
    Err(e)=>self.error=e
   }
  }
 }
 fn close_viewer_child(&mut self){
  VIEWER_SELECTION.with(|v|*v.borrow_mut()=None);
  if let Some(mut child)=self.viewer_child.take(){
   drop(child.stdin.take());
   let until=std::time::Instant::now()+Duration::from_millis(200);
   while std::time::Instant::now()<until{if matches!(child.try_wait(),Ok(Some(_))){return;}std::thread::sleep(Duration::from_millis(10));}
   let _=child.kill();let _=child.wait();
  }
 }
 fn open_viewer(&mut self){
  if self.viewer||self.quick||self.settings||self.preview.is_none(){return;}
  let Some(key)=self.selected_key()else{return;};let Some(format)=self.chosen.clone()else{return;};
  let viewer_matches=self.viewer_child.as_ref().is_some_and(|c|{
   // The spawned viewer's key/format are tracked separately from the current selection.
   VIEWER_SELECTION.with(|v|v.borrow().as_ref()==Some(&(key,format.clone())))&&c.id()!=0
  });
  if let Some(child)=self.viewer_child.as_mut(){
   if viewer_matches&&matches!(child.try_wait(),Ok(None)){
    let pid=child.id();let prefix=self.t("Буфер обмена — Просмотр изображения","Clipboard — Image viewer");
    if let Err(e)=storage::window_focus::activate(pid,prefix,storage::window_focus::foreground()){self.error=e;}
    return;
   }
  }
  self.close_viewer_child();
  let result=(||->Result<std::process::Child,String>{
   use std::os::windows::process::CommandExt;
   let exe=std::env::current_exe().map_err(|_|"Viewer executable")?;
   let mut cmd=std::process::Command::new(exe);
   cmd.arg("--viewer").arg(if self.en{"--en"}else{"--ru"}).env("APPSHELF_ICED_LAB_DB",&self.path)
    .env("APPSHELF_VIEWER_KEY",serde_json::to_string(&key).map_err(|_|"Viewer key")?).env("APPSHELF_VIEWER_FORMAT",&format)
    .env_remove("APPSHELF_LAB_HOTKEY_UI").env_remove("APPSHELF_HISTORY_HOTKEY").env_remove("APPSHELF_LAB_PASTE_TARGET").env_remove("APPSHELF_UI_MANAGER")
    .stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::inherit()).creation_flags(0x08000000);
   let origin=storage::window_focus::foreground();
   let child=cmd.spawn().map_err(|_|"Cannot start image viewer".to_owned())?;
   let prefix=self.t("Буфер обмена — Просмотр изображения","Clipboard — Image viewer");
   // Keep the child even if Windows refuses foreground activation, so repeated clicks reuse it.
   if let Err(e)=storage::window_focus::activate(child.id(),prefix,origin){self.error=e;}
   Ok(child)
  })();
  match result{Ok(child)=>{self.viewer_child=Some(child);VIEWER_SELECTION.with(|v|*v.borrow_mut()=Some((key,format)));},Err(e)=>self.error=e}
 }
 fn fit_scale(&self,w:u32,h:u32)->f32{
  ((self.prefs.width-32.0).max(1.0)/w as f32).min((self.prefs.height-100.0).max(1.0)/h as f32).min(1.0)
 }
 fn zoom_limit(w:u32,h:u32)->f32{
  (16_384.0/(w.max(h) as f32)).min((32_000_000.0/(w as f32*h as f32)).sqrt()).min(8.0).max(1.0)
 }
 fn recompute_pan(&mut self){if let (Some(scale),Some((w,h)))=(self.zoom,self.detail.as_ref().and_then(|d|d.image_size)){self.pan_max=scrollable::AbsoluteOffset{x:(w as f32*scale-(self.prefs.width-24.0).max(1.0)).max(0.0),y:(h as f32*scale-(self.prefs.height-90.0).max(1.0)).max(0.0)};}}
 fn zoom_by(&mut self,factor:f32){
  if !self.viewer{return;}
  if let Some((w,h))=self.detail.as_ref().and_then(|d|d.image_size){
   let current=self.zoom.unwrap_or_else(||self.fit_scale(w,h));
   self.zoom=Some((current*factor).clamp(0.01,Self::zoom_limit(w,h)));self.pan=false;self.recompute_pan();
  }
 }
 fn update(&mut self,m:Message)->Task<Message>{
  // No hidden history actions, default Enter approval or destructive shortcuts
  // while reviewing. Keep the existing host, window and reply lifecycle intact.
  if self.cleanup.is_some(){
   match &m{
    Message::Escape|Message::Cancel=>{self.cleanup=None;return Task::none();},
    Message::Close|Message::Resized(_)|Message::Tick|Message::PollSettingsReply|
    Message::PreviewCleanup|Message::ApplyCleanup=>{},
    _=>return Task::none()
   }
  }
  // Hosted synthetic UI only. Fixed stage names, never history or input values.
  #[cfg(not(feature="candidate"))]
  if matches!(m,Message::Menu(true)|Message::PreviewCleanup|Message::Select(_))
    && storage::lab_allowed() && std::env::var("APPSHELF_LAB_HISTORY").as_deref()==Ok("CB010"){
   eprintln!("CB010 {}",match m{Message::Menu(true)=>"history-menu",Message::PreviewCleanup=>"age-review",_=>"list-select"});
  }
  match m{
   Message::CleanupDays(days)=>self.set_cleanup_days(days),
   Message::PreviewCleanup=>self.preview_cleanup(),
   Message::ApplyCleanup=>self.apply_cleanup(),
   #[cfg(not(feature="candidate"))]Message::StartupFrame=>storage::lab_startup::mark("interactive",self.error.is_empty() as usize),
   Message::HistoryHotkey(key)=>self.set_hotkey(key,true),Message::HistoryShortcut(n)=>{if self.settings{if let Some(key)=HOTKEYS.get(n as usize){self.set_hotkey(*key,true);}}},
   Message::HistoryViewport(top,height,content)=>{
    if self.show_preview&&!self.quick&&!self.settings&&!self.viewer{
     let page=self.range();
     self.thumbs.observe(&self.path,&self.rows[page],top,height,content);
    }
   },
   Message::PollSettingsReply=>self.read_hotkey_reply(),
   Message::Menu(global)=>{self.context=None;self.menu=if self.menu==Some(global){None}else{Some(global)};},
   Message::OpenSettings=>{self.menu=None;self.manager_request(0x106)},Message::QuickViewport(v)=>{if self.quick{self.quick_offset=v.absolute_offset().y;self.quick_height=v.bounds().height;}},
   Message::ImageClick=>{let now=std::time::Instant::now();if self.image_click.is_some_and(|t|now.duration_since(t)<=Duration::from_millis(450)){self.image_click=None;self.open_viewer();}else{self.image_click=Some(now);}},
   Message::OpenViewer=>self.open_viewer(),
   Message::ZoomFit=>{if self.viewer{self.zoom=None;self.pan=false;}},
   Message::Zoom100=>{if self.viewer{self.zoom=Some(1.0);self.pan=false;self.recompute_pan();}},
   Message::ZoomStep(f)=>self.zoom_by(f),
   Message::PanStart=>{if self.viewer&&self.zoom.is_some(){self.pan=true;}},
   Message::PanEnd=>self.pan=false,
   Message::Viewport(v)=>{if self.viewer{self.pan_offset=v.absolute_offset();self.pan_max=scrollable::AbsoluteOffset{x:(v.content_bounds().width-v.bounds().width).max(0.0),y:(v.content_bounds().height-v.bounds().height).max(0.0)};}},
   Message::Cursor(p)=>{if self.viewer{let old=self.cursor.replace(p);if self.pan{if let Some(old)=old{self.pan_offset=scrollable::AbsoluteOffset{x:(self.pan_offset.x+old.x-p.x).clamp(0.0,self.pan_max.x),y:(self.pan_offset.y+old.y-p.y).clamp(0.0,self.pan_max.y)};return scrollable::scroll_to(scrollable::Id::new("image-pan"),self.pan_offset);}}}},
   Message::QuickClick(id)=>{if self.quick{let now=std::time::Instant::now();let double=self.last_click.is_some_and(|(previous,at)|previous==id&&now.duration_since(at)<=Duration::from_millis(450));self.select(Some(id));self.last_click=if double{None}else{Some((id,now))};if double{return self.update(Message::Paste(false));}}},
   Message::QuickCopy=>{if self.quick{self.error.clear();self.copy(false);if self.error.is_empty(){self.target=None;}}},
   Message::QuickMove(d)=>{if self.quick{return self.update(Message::Move(d));}},
   Message::Enter(plain)=>{if self.confirm.is_some(){return self.update(Message::Apply);}if self.quick{return self.update(Message::Paste(plain));}},
   Message::Split(e)=>{let ratio=e.ratio.clamp(0.28,0.72);self.panes.resize(e.split,ratio);self.prefs.split=ratio;self.dirty=true;},
   Message::RowMenu(id)=>{if !self.quick&&!self.settings{self.select(Some(id));self.context=Some(id);}},Message::DismissMenu=>self.context=None,
   Message::Query(q)=>{self.last_click=None;self.query=q.chars().take(256).collect();self.reload();if self.quick{self.quick_offset=0.0;return scrollable::scroll_to(scrollable::Id::new("quick-list"),scrollable::AbsoluteOffset{x:0.0,y:0.0});}},Message::Filter(f)=>{self.filter=f;self.reload();},Message::Select(id)=>self.select(Some(id)),
   Message::Page(d)=>{
    let target=(self.page as i32+d).clamp(0,self.pages() as i32-1) as usize;
    if self.ensure_rows(target*PAGE){self.page=target.min(self.pages()-1);self.load_page();}
   },
   Message::Refresh=>{self.refresh_preserving();if self.settings{self.recording_request(0x102);}},
   Message::Flag(k,a,v)=>{self.context=None;self.confirm=None;self.modify(k,a,v);},
   Message::Ask(c)=>{self.menu=None;self.context=None;self.confirm=Some(c)},Message::Cancel=>self.confirm=None,
   Message::Apply=>{if let Some(c)=self.confirm.take(){match c{Confirm::Delete(k)=>self.modify(k,2,false),Confirm::Clear(all)=>self.modify([0;32],if all{4}else{3},false)}}},
   Message::Format(f)=>self.choose(f),Message::ToggleMonospace=>{if !self.settings&&!self.quick&&!self.viewer&&self.preview.is_none()&&self.detail.is_some(){self.prefs.monospace=!self.prefs.monospace;self.dirty=true;self.persist();}},Message::TogglePreview=>{self.thumbs=Default::default();self.show_preview=!self.show_preview;self.dirty=true;self.persist();self.load_page();},
   Message::Tick=>{if self.viewer{if self.check_revision(){if let Some(key)=self.viewer_key{if self.watch.as_ref().is_none_or(|s|s.part_names(&key).is_err()){return iced::window::get_latest().and_then(iced::window::close);}}}return Task::none();}if self.viewer_child.as_mut().is_some_and(|c|matches!(c.try_wait(),Ok(Some(_)))){self.viewer_child=None;}self.persist();if self.cleanup.is_none()&&self.confirm.is_none()&&self.check_revision(){self.refresh_preserving();}self.read_hotkey_reply();if self.manager_link{self.manager_request(0x107);}},
   Message::Resized(s)=>{
    if self.show_preview&&!self.quick&&!self.settings&&!self.viewer{
     let page=self.range();
     self.thumbs.resized(&self.path,&self.rows[page],s.height);
    }
    if (340.0..=2400.0).contains(&s.width)&&(300.0..=1600.0).contains(&s.height)&&(self.prefs.width!=s.width||self.prefs.height!=s.height){self.prefs.width=s.width;self.prefs.height=s.height;self.dirty=true;self.recompute_pan();}},
   Message::Move(d)=>{if !self.settings&&self.confirm.is_none()&&!self.rows.is_empty(){let i=self.selected.and_then(|id|self.rows.iter().position(|r|r.id==id)).unwrap_or(0);let next=(i as i32+d).clamp(0,self.row_count() as i32-1) as usize;
    if !self.ensure_rows(next){return Task::none();}
    let next=next.min(self.rows.len()-1);
    if next/PAGE!=self.page{self.page=next/PAGE;self.load_page();}self.last_click=None;self.select(Some(self.rows[next].id));if self.quick{let y=next as f32*59.0;let offset=if y<self.quick_offset{y}else if y+54.0>self.quick_offset+self.quick_height{(y+54.0-self.quick_height).max(0.0)}else{self.quick_offset};if offset!=self.quick_offset{self.quick_offset=offset;return scrollable::scroll_to(scrollable::Id::new("quick-list"),scrollable::AbsoluteOffset{x:0.0,y:offset});}}}},
   Message::FocusSearch=>{if !self.settings{return iced::widget::text_input::focus(search_id());}},
   Message::PinSelected=>{if !self.settings&&!self.quick&&self.confirm.is_none(){if let Some(r)=self.rows.iter().find(|r|Some(r.id)==self.selected){let (k,v)=(r.key,!r.pinned);self.modify(k,0,v);}}},
   Message::FavoriteSelected=>{if !self.settings&&!self.quick&&self.confirm.is_none(){if let Some(r)=self.rows.iter().find(|r|Some(r.id)==self.selected){let (k,v)=(r.key,!r.favorite);self.modify(k,1,v);}}},
   Message::AskDelete=>{if !self.settings&&!self.quick&&self.confirm.is_none(){if let Some(k)=self.selected_key(){self.confirm=Some(Confirm::Delete(k));}}},
   Message::AskClear(all)=>{if !self.settings&&!self.quick&&self.confirm.is_none(){self.confirm=Some(Confirm::Clear(all));}},
   Message::Escape=>{if self.confirm.is_some(){self.confirm=None;}else if self.menu.is_some(){self.menu=None;}else if self.context.is_some(){self.context=None;}else{return self.update(Message::Close);}},
   Message::Shortcut(n)=>{if self.settings{if let Some(key)=HOTKEYS.get(n as usize){self.set_hotkey(*key,false);}}},
   Message::Recording(on)=>{self.error.clear();self.recording_request(if on{0x100}else{0x101});},
   Message::ToggleRecording=>{if self.settings{return self.update(Message::Recording(!self.recording));}},
   Message::Exclusions(s)=>{if self.settings&&!self.privacy_pending{self.exclusions=s.chars().take(3200).collect();}},
   Message::SaveExclusions=>{if self.viewer{self.export()}else{self.save_exclusions()}},
   Message::Diagnostics(reset)=>self.recording_request(if reset{0x105}else{0x104}),
   Message::ToggleDiagnostics=>{
    if self.settings&&self.hotkey.is_some(){
     if self.diagnostics_open{self.diagnostics_open=false;return settings_top();}
     if !self.record_pending&&!self.hotkey_pending&&!self.privacy_pending{
      self.diagnostics_open=true;self.recording_request(0x104);
     }
    }
   },
   Message::SettingsTab(backwards)=>{if self.settings&&self.hotkey.is_some(){
    let focus=if backwards{iced::widget::focus_previous()}else{iced::widget::focus_next()};
    return Task::batch([settings_top(),focus]);
   }},
   Message::SettingsPage(step)=>{if self.settings{
    return scrollable::scroll_by(settings_scroll_id(),scrollable::AbsoluteOffset{x:0.,y:step as f32*(self.prefs.height-58.)});
   }},
   Message::FocusExclusions=>{if self.settings&&self.hotkey.is_some(){return Task::batch([settings_top(),iced::widget::text_input::focus(exclusions_id())]);}},
   Message::Copy(plain)=>{self.menu=None;self.context=None;self.copy(plain)},Message::Export=>{self.menu=None;self.context=None;self.export()},Message::Hotkey(key)=>self.set_hotkey(key,false),
   Message::Paste(plain)=>{if self.quick&&self.paste(plain){self.persist();return iced::window::get_latest().and_then(iced::window::close);}},
   Message::Close=>{self.close_viewer_child();self.persist();storage::window_focus::return_to_origin();return iced::window::get_latest().and_then(iced::window::close);},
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
 fn marker_label(&self,state:storage::diagnostics::MarkerState)->&'static str{
  use storage::diagnostics::MarkerState::*;
  match state{
   NotChecked=>self.t("не проверялся","not checked"),
   Absent=>self.t("отсутствует","absent"),
   Deny=>self.t("явный запрет (0)","explicit deny (0)"),
   Allow=>self.t("разрешение (1)","allow (1)"),
   InvalidValue=>self.t("некорректное значение","invalid value"),
   InvalidSize=>self.t("неверный размер","invalid size"),
   ReadError=>self.t("ошибка чтения","read error")
  }
 }
 fn outcome_label(&self,o:storage::diagnostics::Outcome)->&'static str{
  use storage::diagnostics::Outcome::*;
  match o{
   Saved=>self.t("Сохранено новых клипов","New clips saved"),Duplicate=>self.t("Повтор существующего клипа","Duplicate clip"),
   SameSequence=>self.t("Повтор уведомления Windows","Repeated Windows notification"),Changed=>self.t("Буфер изменился до сохранения","Clipboard changed before save"),
   OwnerUnknown=>self.t("Не определён владелец","Unknown owner"),OwnerExcluded=>self.t("Исключён владелец","Excluded owner"),
   ForegroundExcluded=>self.t("Исключено активное приложение","Excluded foreground app"),ForegroundUnknown=>self.t("Не определено активное приложение","Unknown foreground app"),
   PrivateMarker=>self.t("Маркер приватности","Privacy marker"),Unsupported=>self.t("Неподдерживаемый или повреждённый формат","Unsupported or malformed format"),
   Unavailable=>self.t("Данные недоступны","Data unavailable"),TooLarge=>self.t("Превышен лимит размера","Size limit exceeded"),
   Busy=>self.t("Буфер занят после повторов","Clipboard busy after retries"),StorageError=>self.t("Ошибка хранения","Storage error")
  }
 }
 fn theme(&self)->Theme{app_theme()}
 fn kind<'a>(&self,k:&'a str)->&'a str{match k{"text"=>self.t("Текст","Text"),"image"=>self.t("Изображение","Image"),"files"=>self.t("Файлы","Files"),_=>k}}
 fn viewer_view(&self)->Element<'_,Message>{
  let dimensions=self.detail.as_ref().and_then(|d|d.image_size);
  let zoom_text=match (self.zoom,dimensions){(Some(scale),_)=>format!("{:.0}%",scale*100.0),(None,_)=>self.t("По размеру окна","Fit to window").into()};
  let header=row![button(self.t("По окну","Fit")).on_press(Message::ZoomFit).style(if self.zoom.is_none(){selected_button}else{normal_button}),button("100%").on_press(Message::Zoom100),icon_button(Icon::Minus,self.t("Уменьшить","Zoom out"),Message::ZoomStep(0.8)),icon_button(Icon::Plus,self.t("Увеличить","Zoom in"),Message::ZoomStep(1.25)),text(zoom_text).size(13).width(Length::Fill),button(self.t("Сохранить PNG","Save PNG")).on_press_maybe(self.preview.as_ref().map(|_|Message::Export)),icon_button(Icon::Close,self.t("Закрыть","Close"),Message::Close)].spacing(6).align_y(iced::Alignment::Center);
  let content:Element<'_,Message>=if let (Some(handle),Some((w,h)))=(&self.preview,dimensions){
   let wheel=|delta|{let y=match delta{iced::mouse::ScrollDelta::Lines{y,..}=>y,iced::mouse::ScrollDelta::Pixels{y,..}=>y};Message::ZoomStep(if y>0.0{1.15}else if y<0.0{1.0/1.15}else{1.0})};
   if let Some(scale)=self.zoom{
    let area=iced::widget::mouse_area(image(handle.clone()).width((w as f32*scale).max(1.0)).height((h as f32*scale).max(1.0))).on_press(Message::PanStart).on_release(Message::PanEnd).on_scroll(wheel);
    scrollable(area).direction(scrollable::Direction::Both{vertical:scrollable::Scrollbar::new(),horizontal:scrollable::Scrollbar::new()}).id(scrollable::Id::new("image-pan")).on_scroll(Message::Viewport).width(Length::Fill).height(Length::Fill).into()
   }else{iced::widget::mouse_area(image(handle.clone()).width(Length::Fill).height(Length::Fill).content_fit(iced::ContentFit::Contain)).on_scroll(wheel).into()}
  }else{container(text(self.t("Изображение недоступно","Image unavailable"))).width(Length::Fill).height(Length::Fill).into()};
  let meta=dimensions.map(|(w,h)|format!("{} · {} × {}",storage::format_labels::name(self.chosen.as_deref().unwrap_or(""),self.en),w,h)).unwrap_or_default();
  let mut body=column![header,container(content).width(Length::Fill).height(Length::Fill).style(panel_style),row![text(meta).size(12).width(Length::Fill),text(self.t("Колесо — масштаб · перетаскивание — перемещение · Esc — закрыть","Wheel zoom · drag to pan · Esc close")).size(11)]].spacing(8);
  if !self.notice.is_empty(){body=body.push(text(&self.notice).size(12));}if !self.error.is_empty(){body=body.push(text(&self.error).size(12));}
  container(body).padding(12).width(Length::Fill).height(Length::Fill).into()
 }
 fn settings_view(&self)->Element<'_,Message>{
  use iced::Alignment;
  let live=!self.hotkey_pending&&!self.record_pending&&!self.privacy_pending;
  let names=[self.t("Отключено","Disabled"),"Ctrl+Shift+V","Ctrl+Shift+B","Ctrl+Shift+J","Ctrl+Shift+H"];
  let label=|key|names[HOTKEYS.iter().position(|k|*k==key).unwrap_or(0)];
  let mut body=column![
   text(self.t("Настройки буфера обмена","Clipboard settings")).size(22),
   text(if storage::CANDIDATE{
    self.t("История хранится локально без шифрования. Не копируйте секреты при включённой записи.","History is stored locally without encryption. Do not copy secrets while recording.")
   }else{self.t("Экспериментальный режим. Только тестовые данные.","Experiment. Synthetic data only.")})
    .size(15).color(color(250,209,148))
  ].width(Length::Fill).spacing(7);

  // Only horizontal grouping depends on width. Height always comes from the
  // measured child tree, including actual line wraps and live status messages.
  let stacked=(420.0..610.0).contains(&self.prefs.width);
  let selector_width=if stacked{Length::Fill}else{Length::Fixed(152.0)};
  let shortcut=|title:&'static str,control:Element<'static,Message>|->Element<'static,Message>{
   if stacked{column![text(title).size(15),control].spacing(3).width(Length::Fill).into()}
   else{row![text(title).size(15).width(Length::Fill),control].spacing(6).align_y(Alignment::Center).width(Length::Fill).into()}
  };
  if let Some(key)=self.hotkey{
   let quick=shortcut(self.t("Быстрый доступ","Quick access"),if self.hotkey_pending{
    text(self.t("Применение…","Applying…")).width(selector_width).into()
   }else{
    iced::widget::pick_list(names.to_vec(),Some(label(key)),move |v|Message::Hotkey(HOTKEYS[names.iter().position(|s|*s==v).unwrap_or(0)]))
     .width(selector_width).style(pick_style).menu_style(pick_menu_style).into()
   });
   if let Some(key)=self.history_hotkey{
    let history=shortcut(self.t("История","History"),if self.hotkey_pending{
     text(label(key)).width(selector_width).into()
    }else{
     iced::widget::pick_list(names.to_vec(),Some(label(key)),move |v|Message::HistoryHotkey(HOTKEYS[names.iter().position(|s|*s==v).unwrap_or(0)]))
      .width(selector_width).style(pick_style).menu_style(pick_menu_style).into()
    });
    body=if self.prefs.width>=420.0{body.push(row![quick,history].spacing(16))}
         else{body.push(column![quick,history].spacing(6))};
   }else{body=body.push(quick);}
   body=body.push(text(self.t("Ctrl+1–5 — быстрый доступ; Ctrl+F1–F5 — история","Ctrl+1–5 — quick shortcut; Ctrl+F1–F5 — history shortcut")).size(13));
   let state=if self.record_fault{self.t("Запись остановлена из-за ошибки","Recording stopped on error")}
    else if self.recording{self.t("Запись включена","Recording on")}else{self.t("Запись выключена","Recording off")};
   let action=if self.recording{self.t("Приостановить запись","Pause recording")}
    else if storage::CANDIDATE{self.t("Возобновить запись","Resume recording")}
    else{self.t("Разрешить тестовую запись до закрытия плагина","Allow test recording for this session")};
   let record=button(text(action).size(15)).padding([6,10]).on_press_maybe(live.then_some(Message::Recording(!self.recording)));
   let status=text(state).width(Length::Fill).color(if self.record_fault{color(252,145,145)}else if self.recording{color(141,222,181)}else{color(225,234,249)});
   body=if !storage::CANDIDATE&&!self.recording{body.push(column![status,record].spacing(4))}
    else{body.push(row![status,record].spacing(8).align_y(Alignment::Center))};
   let field=text_input("example.exe; other.exe",&self.exclusions).width(Length::Fill).id(exclusions_id()).style(input_style);
   let field=if self.privacy_pending{field}else{field.on_input(Message::Exclusions)};
   body=body.push(column![
    text(self.t("Дополнительные исключения (имена EXE через ;)","Additional exclusions (EXE names separated by ;)")).size(14),
    row![field,button(text(self.t("Сохранить","Save")).size(15)).padding([6,10]).on_press_maybe(live.then_some(Message::SaveExclusions))].spacing(8).align_y(Alignment::Center),
    text(self.t("Парольные менеджеры и приватные форматы исключаются автоматически.","Password managers and privacy-marked formats are excluded automatically.")).size(13),
    text(self.t("Ctrl+R — запись; Ctrl+E — исключения; Ctrl+S — сохранить","Ctrl+R — recording; Ctrl+E — exclusions; Ctrl+S — save")).size(13)
   ].spacing(4));
   body=body.push(self.cleanup_settings());
   if storage::privacy::Policy::load(&self.path).is_err(){body=body.push(text(self.t("Настройки приватности повреждены. Сохраните корректный список.","Privacy settings damaged. Save a valid list.")).size(14));}
  }else{body=body.push(text(self.t("Настройка недоступна вне тестового стенда","Unavailable outside the test harness")));}
  if !self.notice.is_empty(){body=body.push(text(&self.notice).size(15));}
  if !self.error.is_empty(){body=body.push(text(&self.error).size(15).color(color(252,145,145)));}
  if self.hotkey.is_some(){
   let toggle=if self.diagnostics_open{self.t("Свернуть диагностику","Hide diagnostics")}else{self.t("Диагностика записи","Capture diagnostics")};
   body=body.push(row![
    button(text(toggle).size(15)).padding([6,10]).on_press_maybe((self.diagnostics_open||live).then_some(Message::ToggleDiagnostics)),
    text("Ctrl+D").size(13).width(Length::Fill),
    text(format!("{}: {}",self.t("Сборка","Build"),storage::TEST_BUILD_ID)).size(13)
   ].spacing(8).align_y(Alignment::Center));
   if self.diagnostics_open{
    body=body.push(text(self.t("Только счётчики текущего сеанса и причины. Содержимое буфера не сохраняется в диагностике.","Session counters and reasons only. Diagnostics do not store clipboard contents.")).size(13));
    body=body.push(row![
     button(text(self.t("Обновить диагностику","Refresh diagnostics")).size(15)).padding([6,10]).on_press_maybe(live.then_some(Message::Diagnostics(false))),
     button(text(self.t("Сбросить счётчики","Reset counters")).size(15)).padding([6,10]).on_press_maybe(live.then_some(Message::Diagnostics(true)))
    ].spacing(8).wrap());
    if let Some(d)=&self.diagnostics{
     body=body.push(text(format!("{}: {}",self.t("Всего результатов","Total outcomes"),d.total())));
     for o in storage::diagnostics::Outcome::ALL{body=body.push(text(format!("{}: {}",self.outcome_label(o),d.counts[o as usize])).size(13));}
     body=body.push(text(format!("{}: {}",self.t("Повторы после изменения буфера","Retries after clipboard change"),d.changed_retries)).size(13));
     body=body.push(text(format!("{}: {}",self.t("Успешно восстановлено после изменения","Recovered after clipboard change"),d.recovered_after_change)).size(13));
     body=body.push(text(self.t("Последние события (сначала новые)","Recent events (newest first)")).size(15));
      for e in d.recent.iter().rev(){
       let detail=e.detail.as_deref().map(|v|format!(" ({})",match v{
        "owner_window_missing"=>self.t("Нет окна-владельца","No owner window"),
        "owner_pid_unavailable"=>self.t("PID владельца недоступен","Owner PID unavailable"),
        "owner_process_unavailable"=>self.t("Процесс владельца недоступен","Owner process unavailable"),
        "rdp_marker_override"=>self.t("Системный RDP: разрешена локальная история","System RDP: local history allowed"),
        _=>v
       })).unwrap_or_default();body=body.push(text(format!("{} {} — {}{}",(storage::storage::now_ms().saturating_sub(e.at)/1000).max(0),self.t("сек. назад","sec ago"),self.outcome_label(e.outcome),detail)).size(13));
       if let Some(states)=e.markers{
        for (name,state) in storage::diagnostics::MARKER_NAMES.into_iter().zip(states){
         body=body.push(text(format!("  {name}: {}",self.marker_label(state))).size(13));
        }
       }
       if e.omitted!=0{
        let formats=[(1,"Unicode"),(2,"HTML"),(4,"RTF"),(8,"PNG/DIB"),(16,"files")].into_iter().filter_map(|(mask,name)|(e.omitted&mask!=0).then_some(name)).collect::<Vec<_>>().join(", ");
        body=body.push(text(format!("  {}: {formats}",self.t("Пропущены временно недоступные форматы","Temporarily unavailable formats omitted"))).size(13));
       }
      }
    }
   }
  }
  // Iced 0.13's embedded scrollbar spacing makes the rail unconditional.
  // Reserve only a horizontal gutter inside the content. The native overflow
  // check now owns visibility and the thumb can never cover the Save button.
  let content=container(body).width(Length::Fill).padding(iced::Padding{right:14.0,..Default::default()});
  let panel=scrollable(content).id(settings_scroll_id()).width(Length::Fill).height(Length::Fill)
   .direction(scrollable::Direction::Vertical(scrollable::Scrollbar::new().width(8).scroller_width(8)));
  container(panel).padding(iced::Padding{top:12.0,bottom:12.0,left:16.0,right:4.0}).width(Length::Fill).height(Length::Fill).into()
 }
 fn view(&self)->Element<'_,Message>{
  #[cfg(not(feature="candidate"))]
  if storage::lab_startup::enabled(){
   static FIRST:std::sync::Once=std::sync::Once::new();
   FIRST.call_once(||storage::lab_startup::mark("view",self.range().len()));
  }
  if let Some(review)=&self.cleanup{return self.cleanup_view(review);}
  if self.viewer{return self.viewer_view();}
  if self.settings{return self.settings_view();}
  if self.quick{
   let mut items=Column::new().spacing(5);
   for r in &self.rows{
     let label=column![text(if r.title=="Image"&&r.kind=="image"{self.kind("image")}else{r.title.as_str()}).size(15),text(format!("{} · {}",storage::format_labels::badges(&r.format_names,self.en),r.source)).size(10).wrapping(iced::widget::text::Wrapping::None)].spacing(3);
    let entry:Element<'_,Message>=if let Some(handle)=self.thumbs.get(&r.id){row![image(handle.clone()).width(48).height(36),label].spacing(8).align_y(iced::Alignment::Center).into()}else{label.into()};
    items=items.push(button(entry).width(Length::Fill).height(54).on_press(Message::QuickClick(r.id)).style(if self.selected==Some(r.id){selected_button}else{normal_button}));
   }
   let hint=if self.target.is_some(){self.t("Вверх/Вниз — выбор; Enter — вставить; Shift+Enter — текст; Esc — закрыть","Up/Down select; Enter paste; Shift+Enter plain; Esc close")}else{self.t("Enter — копировать · Ctrl+C — копировать · Esc — закрыть","Enter Copy · Ctrl+C Copy · Esc Close")};
   let can=self.selected_key().is_some();let plain=self.rows.iter().find(|r|Some(r.id)==self.selected).is_some_and(|r|r.formats&1!=0);
   let label=if self.target.is_some(){self.t("Вставить","Paste")}else{self.t("Копировать","Copy")};
   let mut body=column![row![text(self.t("Быстрый доступ","Quick access")).size(20).width(Length::Fill),icon_button(Icon::Refresh,self.t("Обновить","Refresh"),Message::Refresh)],text_input(self.t("Поиск в истории","Search history"),&self.query).id(search_id()).on_input(Message::Query).style(input_style),scrollable(items).id(scrollable::Id::new("quick-list")).on_scroll(Message::QuickViewport).height(Length::Fill)].spacing(8);
   if let Some(handle)=&self.preview{
    let dims=self.detail.as_ref().and_then(|d|d.image_size).map(|(w,h)|format!("{} × {}",w,h)).unwrap_or_default();
    let height=(self.prefs.height*0.38).clamp(100.0,340.0);
    body=body.push(container(column![row![text(self.t("Предпросмотр","Preview")).size(13).width(Length::Fill),text(dims).size(11)].align_y(iced::Alignment::Center),image(handle.clone()).width(Length::Fill).height(Length::Fill).content_fit(iced::ContentFit::Contain)].spacing(4)).padding(8).width(Length::Fill).height(height).style(panel_style));
   }else if self.rows.iter().any(|r|Some(r.id)==self.selected&&r.formats&8!=0){
    body=body.push(text(self.t("Предпросмотр изображения недоступен","Image preview unavailable")).size(12));
   }
   body=body.push(text(hint).size(11)).push(row![button(label).on_press_maybe(can.then_some(Message::Paste(false))),button(self.t("Только текст","Plain text")).on_press_maybe(plain.then_some(Message::Paste(true))),icon_button(Icon::Copy,self.t("Только копировать","Copy only"),Message::QuickCopy),icon_button(Icon::Close,self.t("Закрыть","Close"),Message::Close)].spacing(6));
   if !self.notice.is_empty(){body=body.push(text(&self.notice).size(12));}if !self.error.is_empty(){body=body.push(text(&self.error).size(12));}
   return container(body).padding(14).width(Length::Fill).height(Length::Fill).into();
  }
  let history_menu=icon_button(Icon::More,self.t("Действия с историей","History actions"),Message::Menu(true));
  let mut actions=row![
   icon_button(Icon::Refresh,self.t("Обновить","Refresh"),Message::Refresh),
   icon_button(Icon::Panel,if self.show_preview{self.t("Скрыть просмотр","Hide preview")}else{self.t("Показать просмотр","Show preview")},Message::TogglePreview)].spacing(6).align_y(iced::Alignment::Center);
  if self.manager_link{actions=actions.push(icon_button(Icon::Settings,self.t("Настройки","Settings"),Message::OpenSettings));}
  actions=actions.push(history_menu);
   let names=[self.t("Всё","All"),self.t("Текст (TXT)","Text (TXT)"),self.t("Изображения","Images"),self.t("Файлы","Files"),self.t("Избранное","Favorites"),self.t("Закреплённые","Pinned"),self.t("Ссылки","Links"),"HTML","RTF"];
  let filters=iced::widget::pick_list(names.to_vec(),Some(names[self.filter]),move |label|Message::Filter(names.iter().position(|s|*s==label).unwrap_or(0))).style(pick_style).menu_style(pick_menu_style);
  let search=text_input(self.t("Поиск","Search history"),&self.query).id(search_id()).on_input(Message::Query).style(input_style);
  let title=text(self.t("История буфера","Clipboard history")).size(20);
  let header:Element<'_,Message>=if self.prefs.width>=720.0{
   row![title,search,filters,actions].spacing(8).align_y(iced::Alignment::Center).into()
  }else{
   let title=if self.prefs.width<380.0{text(self.t("История","History")).size(20)}else{title};
   column![
    row![title.width(Length::Fill),actions].spacing(6).align_y(iced::Alignment::Center),
    row![search,filters].spacing(6).align_y(iced::Alignment::Center)
   ].spacing(6).into()
  };
  let mut rows=Column::new().spacing(history_thumbnails::GAP);
  for i in self.range(){let r=&self.rows[i];
   // Clip the summary only. The full preview and original content remain intact.
   let name=if r.title=="Image"&&r.kind=="image"{self.kind("image")}else{r.title.as_str()};
   let tags=storage::format_labels::badges(&r.format_names,self.en);
   let tags=if tags.is_empty(){self.t("Форматы недоступны","Formats unavailable").to_owned()}else{tags};
   let stamp=format!("{tags} · {}",local_stamp(r.captured));
   let caption=text(stamp.clone()).size(11).color(color(188,205,230)).wrapping(iced::widget::text::Wrapping::None);
   let meta_text=tooltip(container(caption).width(Length::Fill).clip(true),text(stamp).size(12),tooltip::Position::Bottom);
   let mut meta=row![].spacing(4).align_y(iced::Alignment::Center);
   // Protected markers precede potentially long format badges, even in a narrow pane.
   if r.pinned{meta=meta.push(icon(Icon::Pin,ICON_BLUE,14.));}
   if r.favorite{meta=meta.push(icon(Icon::Star,ICON_GOLD,14.));}
   let summary=container(text(name).size(14).wrapping(iced::widget::text::Wrapping::None)).width(Length::Fill).clip(true);
   let label=column![summary,meta.push(meta_text)].spacing(1).width(Length::Fill);
   let mut content=row![].spacing(8).align_y(iced::Alignment::Center);
   if let Some(handle)=self.thumbs.get(&r.id){
    content=content.push(image(handle.clone()).width(44).height(34).content_fit(iced::ContentFit::Contain));
   }
   let entry=button(content.push(label)).padding([5,8]).width(Length::Fill).height(history_thumbnails::ROW_HEIGHT).clip(true)
    .on_press(Message::Select(r.id)).style(if self.selected==Some(r.id){history_selected}else{history_button});
   rows=rows.push(iced::widget::mouse_area(entry).on_right_press(Message::RowMenu(r.id)));
   if self.context==Some(r.id){
    let mut actions=Column::new().spacing(4)
     .push(button(self.t("Копировать","Copy")).on_press(Message::Copy(false)).width(Length::Fill))
     .push(button(self.t("Только текст","Plain text")).on_press_maybe((r.formats&1!=0).then_some(Message::Copy(true))).width(Length::Fill))
     .push(button(if r.pinned{self.t("Открепить","Unpin")}else{self.t("Закрепить","Pin")}).on_press(Message::Flag(r.key,0,!r.pinned)).width(Length::Fill))
     .push(button(if r.favorite{self.t("Из избранного","Unfavorite")}else{self.t("В избранное","Favorite")}).on_press(Message::Flag(r.key,1,!r.favorite)).width(Length::Fill))
     .push(button(self.t("Удалить","Delete")).on_press(Message::Ask(Confirm::Delete(r.key))).width(Length::Fill));
    actions=actions.push(button(self.t("Закрыть меню","Close menu")).on_press(Message::DismissMenu).width(Length::Fill));
    rows=rows.push(container(actions).padding(6).width(Length::Fill).style(panel_style));
   }
  }
  // Leave the rail outside the hit area. Scrollbar::spacing in Iced 0.13
  // would draw a permanent track even when the list fits.
  let gutter=iced::Padding{right:12.0,..Default::default()};
  let list=scrollable(container(rows).padding(gutter).width(Length::Fill)).direction(history_rail()).width(Length::Fill).height(Length::Fill);
  let list=if self.show_preview{list.on_scroll(|v|Message::HistoryViewport(v.absolute_offset().y,v.bounds().height,v.content_bounds().height))}else{list};
  let list=container(list).padding(4).width(Length::Fill).height(Length::Fill).style(panel_style);
  let mut preview=column![].spacing(5).width(Length::Fill).height(Length::Fill);
  if let Some(r)=self.selected.and_then(|id|self.rows.iter().find(|r|r.id==id)){
   let mut tools=row![
    icon_action(Icon::Pin,if r.pinned{ICON_BLUE}else{ICON_NORMAL},if r.pinned{self.t("Открепить","Unpin")}else{self.t("Закрепить","Pin")},Some(Message::Flag(r.key,0,!r.pinned))),
    icon_action(Icon::Star,if r.favorite{ICON_GOLD}else{ICON_NORMAL},if r.favorite{self.t("Из избранного","Unfavorite")}else{self.t("В избранное","Favorite")},Some(Message::Flag(r.key,1,!r.favorite))),
    icon_button(Icon::Copy,self.t("Копировать","Copy"),Message::Copy(false))].spacing(4).align_y(iced::Alignment::Center);
   if self.preview.is_some(){tools=tools.push(icon_button(Icon::Expand,self.t("Открыть изображение","Open image"),Message::OpenViewer));}
   tools=tools.push(icon_button(Icon::More,self.t("Дополнительные действия","More actions"),Message::Menu(false)));
   // At a narrow split, reserve room for the actual actions, not a duplicated title.
   if (self.prefs.width-24.0)*(1.0-self.prefs.split)>=350.0{
    preview=preview.push(row![text(self.t("Предпросмотр","Preview")).size(17).width(Length::Fill),tools].spacing(4).align_y(iced::Alignment::Center));
   }else{preview=preview.push(tools.wrap());}
   if self.menu==Some(false){
    let mut actions=Column::new().spacing(4);
    if r.formats&1!=0{actions=actions.push(button(self.t("Только текст","Plain text")).on_press(Message::Copy(true)).width(Length::Fill));}
    if self.preview.is_some(){actions=actions.push(button(self.t("Сохранить PNG","Save PNG")).on_press(Message::Export).width(Length::Fill));}
    else if self.detail.is_some(){
     actions=actions.push(button(if self.prefs.monospace{self.t("Обычный шрифт","Proportional font")}else{self.t("Моноширинный шрифт","Monospace font")}).on_press(Message::ToggleMonospace).width(Length::Fill));
    }
    actions=actions.push(button(self.t("Удалить","Delete")).on_press(Message::Ask(Confirm::Delete(r.key))).width(Length::Fill));
    preview=preview.push(container(actions).padding(6).width(Length::Fill).style(panel_style));
   }
   preview=preview.push(text(format!("{} · {} · {} {}",local_stamp(r.captured),r.source,r.bytes,self.t("байт","bytes"))).size(11));
  }else{preview=preview.push(text(self.t("Предпросмотр","Preview")).size(17));}
   if self.formats.len()>1{
    let choices=self.formats.iter().map(|id|storage::format_labels::Choice{id:id.clone(),en:self.en}).collect::<Vec<_>>();
    let chosen=self.chosen.as_ref().map(|id|storage::format_labels::Choice{id:id.clone(),en:self.en});
    preview=preview.push(iced::widget::pick_list(choices,chosen,|choice:storage::format_labels::Choice|Message::Format(choice.id)).style(pick_style).menu_style(pick_menu_style));
   }else if let Some(id)=self.chosen.as_deref(){preview=preview.push(text(storage::format_labels::name(id,self.en)).size(12));}
  if let Some(handle)=&self.preview{
   preview=preview.push(iced::widget::mouse_area(container(image(handle.clone()).width(Length::Fill).height(Length::Fill).content_fit(iced::ContentFit::Contain)).width(Length::Fill).height(Length::Fill)).on_press(Message::ImageClick));
    if let Some((w,h))=self.detail.as_ref().and_then(|d|d.image_size){preview=preview.push(text(format!("{} · {} × {}",storage::format_labels::name(self.chosen.as_deref().unwrap_or(""),self.en),w,h)).size(11));}
  }else if let Some(d)=&self.detail{
   let body=if d.body.is_empty(){self.t("Предпросмотр недоступен","Preview unavailable")}else{&d.body};
   let mut label=text(preview_text(body)).size(15).width(Length::Fill).shaping(iced::widget::text::Shaping::Advanced).wrapping(iced::widget::text::Wrapping::WordOrGlyph);
   if self.prefs.monospace{label=label.font(iced::Font::MONOSPACE);}
   preview=preview.push(scrollable(container(label).width(Length::Fill).padding(gutter)).direction(history_rail()).width(Length::Fill).height(Length::Fill));
  }else{preview=preview.push(text(self.t("Нет записей","No entries")));}
  let details=container(preview).padding(8).width(Length::Fill).height(Length::Fill).style(panel_style);
  let mut footer=column![].spacing(4);
  if let Some(c)=self.confirm{
   let prompt=match c{Confirm::Delete(_)=>self.t("Удалить выбранную запись?","Delete selected entry?"),Confirm::Clear(false)=>self.t("Удалить незакреплённые записи?","Delete unpinned entries?"),Confirm::Clear(true)=>self.t("Удалить ВСЮ историю, включая закреплённые?","Delete ALL history, including pinned entries?")};
   footer=footer.push(row![text(prompt).size(13).width(Length::Fill),button(self.t("Подтвердить","Confirm")).on_press(Message::Apply),button(self.t("Отмена","Cancel")).on_press(Message::Cancel)].spacing(8));
  }
  if !self.notice.is_empty(){footer=footer.push(text(&self.notice).size(12));}
  if !self.error.is_empty(){footer=footer.push(text(&self.error).size(12));}
  let mut status=row![].spacing(8).align_y(iced::Alignment::Center);
  if self.manager_link{let (label,rgb)=if self.record_fault{(self.t("Ошибка записи","Recording error"),[226,112,123])}else if self.recording{(self.t("Запись","Recording"),[110,195,155])}else{(self.t("Пауза","Paused"),[216,184,108])};status=status.push(icon(Icon::Dot,rgb,12.)).push(text(label).size(12).color(color(rgb[0],rgb[1],rgb[2])));}
  status=status.push(text(format!("{}: {} | {}: {}/{}",self.t("Записей","Entries"),self.row_count(),self.t("Страница","Page"),self.page+1,self.pages())).size(12).width(Length::Fill)).push(icon_action(Icon::Left,ICON_NORMAL,self.t("Предыдущая страница","Previous page"),(self.page>0).then_some(Message::Page(-1)))).push(icon_action(Icon::Right,ICON_NORMAL,self.t("Следующая страница","Next page"),(self.page+1<self.pages()).then_some(Message::Page(1))));
  footer=footer.push(status);
  // PaneGrid calls its view once for each pane; construct each element inside
  // that callback through dedicated helpers rather than cloning widgets.
  let main:Element<'_,Message>=if self.show_preview{
   // Elements are move-only, so use RefCell to hand each prebuilt pane out once.
   // PaneGrid 0.13 iterates its pane map exactly once when constructed.
   let left=std::cell::RefCell::new(Some(list));let right=std::cell::RefCell::new(Some(details));
   pane_grid(&self.panes,|_,is_preview,_|pane_grid::Content::new(if *is_preview{right.borrow_mut().take().expect("preview pane")}else{left.borrow_mut().take().expect("list pane")})).spacing(8).on_resize(8,Message::Split).height(Length::Fill).width(Length::Fill).into()
  }else{list.into()};
  let mut body=column![header].spacing(6);
  if self.menu==Some(true){body=body.push(container(row![
   button(self.t("Очистка по сроку…","Clean up by age…")).on_press_maybe(self.confirm.is_none().then_some(Message::PreviewCleanup)),
   button(self.t("Очистить незакреплённые","Clear unpinned")).on_press(Message::Ask(Confirm::Clear(false))),button(self.t("Очистить всё","Clear all")).on_press(Message::Ask(Confirm::Clear(true)))].spacing(6).wrap()).padding(6).style(panel_style));}
  body=body.push(main).push(footer);
  container(body).padding(8).width(Length::Fill).height(Length::Fill).into()

 }
}
// Convert the stored UTC epoch to the Windows local time without adding dependencies.
#[repr(C)]#[derive(Default)]struct FileTime{low:u32,high:u32}
#[repr(C)]#[derive(Default)]struct SystemTime{year:u16,month:u16,weekday:u16,day:u16,hour:u16,minute:u16,second:u16,millis:u16}
#[link(name="kernel32")]extern "system"{
 fn FileTimeToSystemTime(time:*const FileTime,out:*mut SystemTime)->i32;
 fn SystemTimeToTzSpecificLocalTime(zone:*const std::ffi::c_void,utc:*const SystemTime,out:*mut SystemTime)->i32;
}
fn local_stamp(ms:i64)->String{
 let Some(ticks)=ms.checked_add(11_644_473_600_000).and_then(|v|v.checked_mul(10_000)).and_then(|v|u64::try_from(v).ok())else{return "—".into();};
 let f=FileTime{low:ticks as u32,high:(ticks>>32) as u32};let mut utc=SystemTime::default();let mut local=SystemTime::default();
 if unsafe{FileTimeToSystemTime(&f,&mut utc)}==0{return "—".into();}
 let suffix=if unsafe{SystemTimeToTzSpecificLocalTime(std::ptr::null(),&utc,&mut local)}==0{local=utc;" UTC"}else{""};
 format!("{:02}.{:02}.{:04} {:02}:{:02}{}",local.day,local.month,local.year,local.hour,local.minute,suffix)
}
fn clipboard_icon()->Option<iced::window::Icon>{
 let mut rgba=vec![0u8;32*32*4];
 for y in 0usize..32{for x in 0usize..32{
  let c=if (5..27).contains(&x)&&(4..29).contains(&y){[56,110,178,255]}else{[0,0,0,0]};
  let c=if (8..24).contains(&x)&&(7..26).contains(&y){[226,237,249,255]}else{c};
  let c=if (11..21).contains(&x)&&(2..9).contains(&y){[120,180,248,255]}else{c};
  let c=if (11..21).contains(&x)&&matches!(y,13|17|21){[56,110,178,255]}else{c};
  let i=(y*32+x)*4;rgba[i..i+4].copy_from_slice(&c);
 }}iced::window::icon::from_rgba(rgba,32,32).ok()
}
// One redraw notification only. No recurring animation or timer.
#[cfg(not(feature="candidate"))]
fn first_frame()->iced::Subscription<Message>{
 use std::sync::atomic::{AtomicBool,Ordering};
 static SEEN:AtomicBool=AtomicBool::new(false);
 if !storage::lab_startup::enabled()||SEEN.load(Ordering::Relaxed){return iced::Subscription::none();}
 iced::event::listen_raw(|event,_,_|{
  if let iced::Event::Window(iced::window::Event::RedrawRequested(_))=event{
   if !SEEN.swap(true,Ordering::Relaxed){
    storage::lab_startup::mark("redraw",0);
    return Some(Message::StartupFrame);
   }
  }
  None
 })
}
fn main()->iced::Result{
 if !storage::allowed(){std::process::exit(2);}
 #[cfg(not(feature="candidate"))]storage::lab_startup::mark("main",0);
 let path=PathBuf::from(std::env::var_os("APPSHELF_ICED_LAB_DB").expect("parent path"));
 if !storage::data_path(&path){std::process::exit(2);}
 // An inherited anonymous pipe is held open by the parent; EOF also ends UI on parent crash.
 if std::env::var_os("APPSHELF_LAB_HOTKEY_UI").is_some()||std::env::var_os("APPSHELF_UI_MANAGER").is_some(){
  let (tx,rx)=mpsc::channel();let _=HOTKEY_RX.set(Mutex::new(rx));
  std::thread::spawn(move||{let mut input=std::io::stdin().lock();let mut b=[0u8;8];while input.read_exact(&mut b).is_ok(){
   let tag=u32::from_le_bytes(b[..4].try_into().unwrap());let key=u32::from_le_bytes(b[4..].try_into().unwrap());let diagnostic=if tag==6{if key==0||key>4096{break;}let mut bytes=vec![0;key as usize];if input.read_exact(&mut bytes).is_err(){break;}serde_json::from_slice::<DiagnosticReply>(&bytes).ok()}else{None};if tx.send((tag,key,diagnostic)).is_err(){break;}
  }std::process::exit(0);});
 }else{std::thread::spawn(||{let mut input=std::io::stdin().lock();let mut b=[0u8;1];let _=input.read(&mut b);std::process::exit(0);});}
 let quick=std::env::args().any(|s|s=="--quick");let settings=std::env::args().any(|s|s=="--settings");let viewer=std::env::args().any(|s|s=="--viewer");let mut prefs=preferences(&path,settings,quick);if viewer{prefs.width=1000.0;prefs.height=740.0;}
 #[cfg(not(feature="candidate"))]storage::lab_startup::mark("iced",0);
 iced::application(App::title,App::update,App::view).theme(App::theme)
  .window(iced::window::Settings{size:iced::Size::new(prefs.width,prefs.height),min_size:settings.then_some(iced::Size::new(340.,300.)),icon:clipboard_icon(),exit_on_close_request:false,..Default::default()})
  .subscription(|a|iced::Subscription::batch([
   #[cfg(not(feature="candidate"))]first_frame(),
   iced::time::every(Duration::from_secs(2)).map(|_|Message::Tick),
   if (a.settings&&(a.hotkey_pending||a.record_pending||a.privacy_pending))||a.manager_pending.pending(){iced::time::every(Duration::from_millis(50)).map(|_|Message::PollSettingsReply)}else{iced::Subscription::none()},
   iced::window::resize_events().map(|(_,s)|Message::Resized(s)),
   iced::window::close_requests().map(|_|Message::Close),
   if a.viewer{iced::event::listen_with(|event,_,_|match event{iced::Event::Mouse(iced::mouse::Event::CursorMoved{position})=>Some(Message::Cursor(position)),iced::Event::Mouse(iced::mouse::Event::ButtonReleased(iced::mouse::Button::Left))=>Some(Message::PanEnd),_=>None})}else{iced::Subscription::none()},
   if a.settings{iced::event::listen_with(|event,_,_|{
    use iced::keyboard::{Key,key::Named,Event};
    let iced::Event::Keyboard(Event::KeyPressed{key,modifiers,..})=event else{return None;};
    match key{
     Key::Named(Named::Tab) if !modifiers.control()&&!modifiers.alt()=>Some(Message::SettingsTab(modifiers.shift())),
     Key::Named(Named::PageUp)=>Some(Message::SettingsPage(-1)),
     Key::Named(Named::PageDown)=>Some(Message::SettingsPage(1)),
     Key::Character(c) if c.eq_ignore_ascii_case("d")&&modifiers.control()&&!modifiers.alt()&&!modifiers.shift()=>Some(Message::ToggleDiagnostics),
     _=>None
    }
   })}else{iced::Subscription::none()},
   iced::event::listen_with(|event,status,_|{
    #[cfg(not(feature="candidate"))]
    if let iced::Event::Mouse(iced::mouse::Event::ButtonPressed(_)|iced::mouse::Event::ButtonReleased(_))=&event{
     if storage::lab_allowed() && std::env::var("APPSHELF_LAB_HISTORY").as_deref()==Ok("CB010"){
      eprintln!("CB010 pointer {status:?}");
     }
    }
    use iced::keyboard::{Key,key::Named,Event};
    let iced::Event::Keyboard(Event::KeyPressed{key,modifiers,..})=event else{return None;};
    match key{
     Key::Named(Named::F1) if modifiers.control()=>Some(Message::HistoryShortcut(0)),
     Key::Named(Named::F2) if modifiers.control()=>Some(Message::HistoryShortcut(1)),
     Key::Named(Named::F3) if modifiers.control()=>Some(Message::HistoryShortcut(2)),
     Key::Named(Named::F4) if modifiers.control()=>Some(Message::HistoryShortcut(3)),
     Key::Named(Named::F5) if modifiers.control()=>Some(Message::HistoryShortcut(4)),
     Key::Named(Named::Enter) if modifiers.control()=>Some(Message::Paste(modifiers.shift())),
     Key::Named(Named::Escape)=>Some(Message::Escape),Key::Named(Named::F11)=>Some(Message::OpenViewer),
     Key::Character(c) if modifiers.control()&&!modifiers.alt()&&!modifiers.shift()=>match c.to_ascii_lowercase().as_str(){
      "c"=>Some(Message::QuickCopy),"f"=>Some(Message::FocusSearch),"p"=>Some(Message::PinSelected),"d"=>Some(Message::FavoriteSelected),"r"=>Some(Message::ToggleRecording),"e"=>Some(Message::FocusExclusions),"s"=>Some(Message::SaveExclusions),
      "1"=>Some(Message::Shortcut(0)),"2"=>Some(Message::Shortcut(1)),"3"=>Some(Message::Shortcut(2)),"4"=>Some(Message::Shortcut(3)),"5"=>Some(Message::Shortcut(4)),_=>None
     },
     Key::Named(Named::Delete) if modifiers.control()=>Some(Message::AskClear(modifiers.shift())),
     Key::Named(Named::Enter)=>Some(Message::Enter(modifiers.shift())),
     Key::Named(Named::Delete) if status==iced::event::Status::Ignored=>Some(Message::AskDelete),
     Key::Named(Named::ArrowDown) if status==iced::event::Status::Ignored=>Some(Message::Move(1)),
     Key::Named(Named::ArrowUp) if status==iced::event::Status::Ignored=>Some(Message::Move(-1)),
     Key::Named(Named::ArrowDown)=>Some(Message::QuickMove(1)),Key::Named(Named::ArrowUp)=>Some(Message::QuickMove(-1)),
     _=>None
    }
   })
  ]))
  .run_with(move ||{
   #[cfg(not(feature="candidate"))]storage::lab_startup::mark("init",0);
   let app=App::new();
   #[cfg(not(feature="candidate"))]storage::lab_startup::mark("initial_height",app.prefs.height.ceil() as usize);
   #[cfg(not(feature="candidate"))]storage::lab_startup::mark("page",app.range().len());
   (app,if quick{iced::widget::text_input::focus(search_id())}else{Task::none()})
  })
}


#[cfg(all(test,not(feature="candidate")))]
#[path="../../tests/history_startup/mod.rs"]
mod history_startup;

#[cfg(test)]mod tests{
 use super::*;
 use storage::storage::{Store as Db,Snapshot,Part,Limits,now_ms};
 #[test]fn all_dropdowns_use_explicit_dark_menu_and_readable_text(){
  for theme in [app_theme(),Theme::Light,Theme::Dark]{
   let menu=pick_menu_style(&theme);
   assert_eq!(menu.background,Background::Color(color(23,32,48)));
   assert_eq!(menu.text_color,color(225,234,249));
   assert_eq!(menu.selected_background,Background::Color(color(42,65,102)));
   assert_eq!(menu.selected_text_color,menu.text_color);
   for status in [iced::widget::pick_list::Status::Active,iced::widget::pick_list::Status::Hovered,iced::widget::pick_list::Status::Opened]{
    let field=pick_style(&theme,status);assert_eq!(field.text_color,menu.text_color);
    assert_eq!(field.background,Background::Color(color(36,49,69)));
   }
  }
  // Both shortcut selectors, filters and format choices must bind the overlay style.
  let source=include_str!("ui.rs").split("#[cfg(test)]mod tests").next().unwrap();
  assert_eq!(source.matches(".style(pick_style)").count(),4);
  assert_eq!(source.matches(".style(pick_style).menu_style(pick_menu_style)").count(),4);
 }
 fn clip(v:&str)->Snapshot{Snapshot{source:"synthetic.exe".into(),parts:vec![Part::new("unicode",v.encode_utf16().flat_map(u16::to_le_bytes).collect())]}}
 fn send(a:&mut App,m:Message){drop(a.update(m));assert!(a.error.is_empty(),"UI state error: {}",a.error);}
  fn fixture()->(PathBuf,Db){
   assert!(storage::allowed());
   let base=if storage::CANDIDATE{std::env::temp_dir().join("opencode")}else{PathBuf::from(std::env::var_os("RUNNER_TEMP").unwrap())};
   let root=base.join(format!("manager-tests-{}-{}",std::process::id(),now_ms()));
   let path=if storage::CANDIDATE{root.join("Plugins/Data/mishakov1c.clipboard/history.sqlite")}else{root.join("lab-history.sqlite")};
  std::fs::create_dir_all(path.parent().unwrap()).unwrap();let db=Db::open(&path,Limits::default()).unwrap();(path,db)
 }
 #[test]
 fn compact_history_reflow_and_review_never_write_clipboard_data(){
  let (path,mut db)=fixture();
  let old=now_ms()-19*86_400_000;
  let samples=["first\r\nsecond\tcolumn", "закреплено и в избранном", "сохранённый текст"];
  for (i,s) in samples.iter().enumerate(){db.save(&clip(s),old+i as i64).unwrap();}
  let key=storage::storage::digest(&storage::storage::encode(&clip(samples[1])).unwrap());
  db.set_flag(&key,true,true).unwrap();
  db.set_flag(&key,false,true).unwrap();
  let before=db.revision().unwrap();
  for en in [false,true]{
   let mut a=App::with_path(path.clone(),en,false,false);
   a.manager_link=true;
   assert_eq!(a.rows.len(),3);
   let id=a.rows.iter().find(|r|r.key==key&&r.pinned&&r.favorite).unwrap().id;
   send(&mut a,Message::Select(id));
   for (w,h) in [(340.,300.),(640.,380.),(719.,425.),(720.,425.),(900.,500.),(1920.,1080.)]{
    send(&mut a,Message::Resized(iced::Size::new(w,h)));
    drop(a.view());
    assert_eq!(a.selected_key(),Some(key));
    assert_eq!(a.detail.as_ref().unwrap().body,samples[1]);
   }
   send(&mut a,Message::Menu(true));drop(a.view());
   send(&mut a,Message::PreviewCleanup);drop(a.view());
   let plan=&a.cleanup.as_ref().unwrap().plan;
   assert_eq!((plan.days(),plan.remove(),plan.keep()),(14,2,1));
   send(&mut a,Message::Escape);drop(a.view());
   assert!(a.cleanup.is_none());
   assert_eq!(a.selected_key(),Some(key));
   assert_eq!(db.revision().unwrap(),before);
   assert_eq!(db.count().unwrap(),3);
   for s in samples{
    let original=clip(s);
    let k=storage::storage::digest(&storage::storage::encode(&original).unwrap());
    assert_eq!(db.read(&k).unwrap(),Some(original.parts));
   }
  }
  drop(db);std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
 }
 #[test]
 fn manual_cleanup_does_not_create_missing_history() {
     let (path,db) = fixture();
     drop(db);
     // A second, empty synthetic profile using the same allowed path shape.
     let root = path.parent().unwrap().join("fresh");
     let empty = if storage::CANDIDATE { root.join("Plugins/Data/mishakov1c.clipboard/history.sqlite") }
                 else { root.join("lab-history.sqlite") };
     std::fs::create_dir_all(empty.parent().unwrap()).unwrap();
     let mut s=App::with_path(empty.clone(),false,true,false);
     s.hotkey=Some(0);
     send(&mut s,Message::PreviewCleanup);
     let p=&s.cleanup.as_ref().unwrap().plan;
     assert_eq!((p.days(),p.remove(),p.keep()),(14,0,0));
     send(&mut s,Message::ApplyCleanup);
     send(&mut s,Message::Cancel);
     assert!(!empty.exists());
     assert!(!empty.parent().unwrap().join("settings.json").exists());
     std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
 }
 #[test]
 fn manual_cleanup_settings_threshold_does_not_open_history_or_remove_entries() {
     let (path, mut db) = fixture();
     let now=now_ms();
     db.save(&clip("synthetic original"),now-16*86400000).unwrap();
     let original=std::fs::read(&path).unwrap();
     let previous=serde_json::json!({"dark":true,"preview":true,"width":650.0,"height":380.0,"split":0.55});
     storage::preferences::save(&path,"settings.json",&previous).unwrap();
     for en in [true,false] {
         let mut s=App::with_path(path.clone(),en,true,false);
         s.hotkey=Some(0x4a);
         s.history_hotkey=Some(0x48);
         send(&mut s,Message::PreviewCleanup);
         assert_eq!(s.cleanup.as_ref().unwrap().plan.days(),14);
         send(&mut s,Message::Escape);
         for d in [7,30,14] {
             send(&mut s,Message::CleanupDays(d));
             let pref=preferences(&path,true,false);
             assert_eq!(pref.manual_cleanup_days,Some(d));
             assert_eq!(pref.split,0.55);
             assert!(s.watch.is_none()&&s.rows.is_empty()&&s.detail.is_none()&&s.cleanup.is_none());
             assert_eq!(std::fs::read(&path).unwrap(),original);
             send(&mut s,Message::PreviewCleanup);
             let p=&s.cleanup.as_ref().unwrap().plan;
             assert_eq!((p.days(),p.remove(),p.keep()),if d==30{(30,0,1)}else{(d,1,0)});
             for (w,h) in [(650.,380.),(500.,408.),(340.,300.)] {
                 send(&mut s,Message::Resized(iced::Size::new(w,h)));
                 drop(s.view());
             }
             send(&mut s,Message::Enter(false));
             send(&mut s,Message::AskClear(true));
             send(&mut s,Message::Apply);
             assert!(s.cleanup.is_some()&&s.confirm.is_none());
             if d==30 {send(&mut s,Message::ApplyCleanup);}
             send(&mut s,Message::Cancel);
             assert!(s.cleanup.is_none());
             drop(s.view());
         }
         send(&mut s,Message::CleanupDays(0));
         assert_eq!(s.prefs.manual_cleanup_days,Some(14));
         assert_eq!(std::fs::read(&path).unwrap(),original);
     }
     let mut quick=App::with_path(path.clone(),true,false,true);
     send(&mut quick,Message::PreviewCleanup);
     assert!(quick.cleanup.is_none());
     let mut settings=App::with_path(path.clone(),false,true,false);
     settings.hotkey=Some(0x4a);
     send(&mut settings,Message::PreviewCleanup);
     send(&mut settings,Message::ApplyCleanup);
     assert_eq!(db.count().unwrap(),0);
     assert!(settings.notice.contains("Удалено: 1")&&settings.watch.is_none()&&settings.rows.is_empty());
     drop(quick);drop(db);
     std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
 }
 #[test]
 fn manual_cleanup_history_ignores_search_requires_fresh_review_and_keeps_protected() {
     let (path,mut db)=fixture();
     let now=now_ms();
     for name in ["hidden old","visible favorite","pinned","new favorite"] {
         db.save(&clip(name),now-16*86400000).unwrap();
     }
     let key=|v:&str| storage::storage::digest(&storage::storage::encode(&clip(v)).unwrap());
     db.set_flag(&key("visible favorite"),false,true).unwrap();
     db.set_flag(&key("pinned"),true,true).unwrap();
     db.save(&clip("younger"),now-10*86400000).unwrap();
     let mut a=App::with_path(path.clone(),true,false,false);
     send(&mut a,Message::Query("visible".into()));
     send(&mut a,Message::Filter(4));
     assert_eq!(a.rows.len(),1);
     send(&mut a,Message::Menu(true));drop(a.view());
     send(&mut a,Message::PreviewCleanup);
     let p=&a.cleanup.as_ref().unwrap().plan;
     assert_eq!((p.days(),p.remove(),p.keep()),(14,2,3));
     assert_eq!(a.title(),"AppShelf — Clipboard (5)");
     let mut s=App::with_path(path.clone(),true,true,false);
     s.hotkey=Some(0x4a);
     send(&mut s,Message::CleanupDays(7));
     send(&mut a,Message::ApplyCleanup);
     let p=a.cleanup.as_ref().unwrap();
     assert!(p.changed);
     assert_eq!((p.plan.days(),p.plan.remove(),p.plan.keep()),(7,3,2));
     send(&mut a,Message::ApplyCleanup);
     assert_eq!(db.count().unwrap(),5);
     send(&mut a,Message::PreviewCleanup);
     db.set_flag(&key("new favorite"),false,true).unwrap();
     send(&mut a,Message::Tick);
     send(&mut a,Message::ApplyCleanup);
     assert!(a.cleanup.as_ref().unwrap().changed);
     assert_eq!(db.count().unwrap(),5);
     drop(a.view());
     send(&mut a,Message::PreviewCleanup);
     send(&mut a,Message::ApplyCleanup);
     assert!(a.cleanup.is_none()&&a.notice.contains("Deleted: 2")&&a.notice.contains("history: 3"));
     assert_eq!((a.query.as_str(),a.filter,a.rows.len()),("visible",4,1));
     assert_eq!(a.title(),"AppShelf — Clipboard (1)");
     assert_eq!(db.count().unwrap(),3);
     for v in ["visible favorite","pinned","new favorite"] {assert!(db.read(&key(v)).unwrap().is_some());}
     drop(a);drop(db);
     std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
 }
 #[test]fn compact_settings_use_independent_defaults_and_keep_recording_state(){
  let (path,db)=fixture();
  let original=std::fs::read(&path).unwrap();
  for en in [false,true]{
   let mut a=App::with_path(path.clone(),en,true,false);
   assert_eq!((a.prefs.width,a.prefs.height),(650.,380.));
   a.hotkey=Some(0x4a);a.history_hotkey=Some(0x48);a.recording=true;
   a.exclusions="synthetic.exe".into();
   for (w,h) in [(810.,455.),(650.,380.),(500.,408.),(340.,300.)]{
    send(&mut a,Message::Resized(iced::Size::new(w,h)));
    drop(a.view());
    a.diagnostics_open=true;drop(a.view());
    send(&mut a,Message::ToggleDiagnostics);assert!(!a.diagnostics_open);
    send(&mut a,Message::SettingsTab(false));send(&mut a,Message::SettingsTab(true));
    assert_eq!((a.hotkey,a.history_hotkey),(Some(0x4a),Some(0x48)));
    assert!(a.recording&&!a.record_pending&&!a.hotkey_pending&&!a.privacy_pending);
    assert_eq!(a.exclusions,"synthetic.exe");
   }
   a.notice="Saved".into();a.error="Error".into();drop(a.view());
  }
  assert_eq!(preferences(&path,false,false).width,900.);
  assert_eq!(preferences(&path,false,true).width,460.);
  assert_eq!(std::fs::read(&path).unwrap(),original);
  drop(db);std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
 }
 #[test]fn refresh_is_one_clockwise_arrow_in_history_and_quick_access(){
  let pixels=icon_pixels(Icon::Refresh,ICON_NORMAL);
  let alpha=|x:usize,y:usize|pixels[(64*y+x)*4+3];
  // Crown, left, bottom, arc start, then the three points of the top-right arrowhead.
  for (x,y) in [(31,9),(9,31),(31,54),(53,38),(54,10),(54,24),(40,24)]{
   assert!(alpha(x,y)>192,"missing refresh stroke at ({x},{y})");
  }
  for y in 28..35{assert!((32..64).all(|x|alpha(x,y)==0),"closed refresh arc");}
  assert!((17..30).all(|x|alpha(x,37)==0),"unexpected lower arrowhead");
  let source=include_str!("ui.rs").split("#[cfg(test)]mod tests").next().unwrap();
  let (quick,history)=source.split_once("let history_menu=").unwrap();
  let binding=r#"icon_button(Icon::Refresh,self.t("Обновить","Refresh"),Message::Refresh)"#;
  assert_eq!(quick.matches(binding).count(),1);
  assert_eq!(history.matches(binding).count(),1);
 }
 #[test]fn vector_icons_are_visible_distinct_and_colored(){
  let mut unique=std::collections::HashSet::new();
  for k in [Icon::Pin,Icon::Star,Icon::Copy,Icon::Expand,Icon::More,Icon::Refresh,Icon::Panel,Icon::Settings,Icon::Close,Icon::Plus,Icon::Minus,Icon::Left,Icon::Right,Icon::Dot]{
   let pixels=icon_pixels(k,ICON_NORMAL);assert_eq!(pixels.len(),64*64*4);
   let visible=pixels.chunks_exact(4).filter(|p|p[3]>128).count();
   assert!(visible>20&&visible<2500,"icon {k:?}: {visible}");assert!(unique.insert(pixels));
  }
  assert!(icon_pixels(Icon::Pin,ICON_BLUE).chunks_exact(4).any(|p|p[3]>128&&p[..3]==ICON_BLUE));
  assert!(icon_pixels(Icon::Star,ICON_GOLD).chunks_exact(4).any(|p|p[3]>128&&p[..3]==ICON_GOLD));
 }
 #[test]fn image_zoom_bounds(){assert_eq!(App::zoom_limit(16384,512),1.0);assert!(App::zoom_limit(100,100)<=8.0);}
  #[test]fn toolbar_settings_request_is_queued_while_status_pending(){
  let path=std::env::temp_dir().join(format!("clipboard-toolbar-observation-{}-{}",std::process::id(),now_ms())).join("lab-history.sqlite");
  let mut a=App::with_path(path,true,false,false);a.error.clear();a.manager_link=true;a.manager_pending.request(0x107);a.menu=Some(true);
  drop(a.update(Message::OpenSettings));
  assert!(a.manager_pending.pending());assert!(a.menu.is_none());assert!(a.error.is_empty());
   assert_eq!(a.apply_host_reply(7,1,None),Some(0x106));
   assert_eq!(a.apply_host_reply(8,1,None),None);assert!(!a.manager_pending.pending());
  }
  #[test]fn repeated_settings_clicks_complete_through_actual_reply_handler(){
   let path=std::env::temp_dir().join("opencode/clipboard-reply-model-no-data/lab-history.sqlite");
   let mut a=App::with_path(path,true,false,false);a.error.clear();a.manager_link=true;
   for _ in 0..20{
    assert_eq!(a.manager_pending.request(0x107),Some(0x107));
    drop(a.update(Message::OpenSettings));drop(a.update(Message::OpenSettings));
    assert_eq!(a.apply_host_reply(7,1,None),Some(0x106));assert!(a.recording);
    assert_eq!(a.apply_host_reply(8,1,None),None);assert!(!a.manager_pending.pending());
    assert!(a.error.is_empty());
   }
   a.manager_pending.request(0x106);
   assert_eq!(a.apply_host_reply(8,0,None),None);assert!(!a.manager_pending.pending());assert_eq!(a.error,"Cannot open settings");
   assert_eq!(a.manager_pending.request(0x106),Some(0x106));
  }
  #[test]fn reply_receiver_releases_both_status_and_settings_requests(){
   let (tx,rx)=mpsc::channel();assert!(HOTKEY_RX.set(Mutex::new(rx)).is_ok());
   let path=std::env::temp_dir().join("opencode/clipboard-receiver-model-no-data/lab-history.sqlite");
   let mut a=App::with_path(path,true,false,false);a.error.clear();
   for _ in 0..10{
    a.manager_pending.request(0x107);tx.send((7,1,None)).unwrap();a.read_hotkey_reply();assert!(!a.manager_pending.pending());
    a.manager_pending.request(0x106);tx.send((8,1,None)).unwrap();a.read_hotkey_reply();assert!(!a.manager_pending.pending());
   }
  }
 #[test]fn toolbar_local_actions_do_not_depend_on_manager_pending(){
  let path=std::env::temp_dir().join(format!("clipboard-toolbar-local-{}-{}",std::process::id(),now_ms())).join("lab-history.sqlite");
  let mut a=App::with_path(path,true,false,false);a.manager_link=true;a.manager_pending.request(0x107);
  let preview=a.show_preview;drop(a.update(Message::TogglePreview));assert_ne!(a.show_preview,preview);
  drop(a.update(Message::Menu(true)));assert_eq!(a.menu,Some(true));drop(a.update(Message::Menu(true)));assert!(a.menu.is_none());
  a.query="synthetic-search".into();drop(a.update(Message::Refresh));assert_eq!(a.query,"synthetic-search");assert!(a.manager_pending.pending());
 }
  #[test]fn settings_do_not_open_or_reload_history(){
  let path=std::env::temp_dir().join(format!("clipboard-settings-isolation-{}-{}",std::process::id(),now_ms())).join("lab-history.sqlite");
  let mut a=App::with_path(path,true,true,false);
  assert!(a.watch.is_none());assert!(a.rows.is_empty());assert!(a.error.is_empty());
  drop(a.update(Message::Refresh));drop(a.update(Message::Tick));
  assert!(a.watch.is_none());assert!(a.rows.is_empty());assert!(a.detail.is_none());assert!(a.error.is_empty());
  }
  #[test]fn format_filters_labels_and_multi_format_history_are_preserved(){
   let (path,mut db)=fixture();let now=now_ms();
   let mixed=Snapshot{source:"synthetic.exe".into(),parts:vec![Part::new("unicode","mixed".encode_utf16().flat_map(u16::to_le_bytes).collect()),Part::new("html",b"<b>mixed</b>".to_vec()),Part::new("rtf",br"{\rtf1 mixed}".to_vec())]};
   let key=storage::storage::digest(&storage::storage::encode(&mixed).unwrap());
   let mut dib=vec![0;44];dib[..4].copy_from_slice(&40u32.to_le_bytes());dib[4..8].copy_from_slice(&1i32.to_le_bytes());dib[8..12].copy_from_slice(&1i32.to_le_bytes());dib[12]=1;dib[14]=24;
   let clips=vec![clip("text"),Snapshot{source:"synthetic.exe".into(),parts:vec![Part::new("html",b"<b>html only</b>".to_vec())]},Snapshot{source:"synthetic.exe".into(),parts:vec![Part::new("rtf",br"{\rtf1 rtf only}".to_vec())]},mixed.clone(),Snapshot{source:"synthetic.exe".into(),parts:vec![Part::new("dib",dib)]},Snapshot{source:"synthetic.exe".into(),parts:vec![Part::new("files",br#"["C:\\synthetic\\file.txt"]"#.to_vec())]},clip("https://example.invalid/format-test")];
   for (i,clip) in clips.iter().enumerate(){assert!(db.save(clip,now+i as i64).unwrap());}
   db.set_flag(&key,true,true).unwrap();db.set_flag(&key,false,true).unwrap();
   let before=std::fs::read(&path).unwrap();
   for en in [true,false]{
    let mut a=App::with_path(path.clone(),en,false,false);
    for (filter,count) in [7,3,1,1,1,1,1,2,2].into_iter().enumerate(){
     send(&mut a,Message::Filter(filter));assert_eq!(a.rows.len(),count,"filter {filter}");
     for r in &a.rows{assert!(!r.format_names.is_empty());assert!(!storage::format_labels::badges(&r.format_names,en).is_empty());}
     if filter==7{assert!(a.rows.iter().all(|r|r.format_names.iter().any(|id|id=="html")));}
     if filter==8{assert!(a.rows.iter().all(|r|r.format_names.iter().any(|id|id=="rtf")));}
    }
    send(&mut a,Message::Filter(7));let row=a.rows.iter().find(|r|r.key==key).unwrap();
    assert_eq!(storage::format_labels::badges(&row.format_names,en),"TXT · HTML · RTF");
    let selected=row.id;send(&mut a,Message::Select(selected));send(&mut a,Message::Format("html".into()));assert_eq!(a.chosen.as_deref(),Some("html"));
    drop(a.view());
   }
   assert_eq!(db.read(&key).unwrap().unwrap(),storage::storage::decode(&storage::storage::encode(&mixed).unwrap()).unwrap());
   assert_eq!(std::fs::read(&path).unwrap(),before,"format presentation must not rewrite history");
   drop(db);std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
  }
 #[test]fn preview_normalizes_tabs_and_line_endings_only_for_display(){
  let cases=[
   ("\t\tЕсли Истина Тогда\r\n\t\t\tОбъект.Записать();\r\n\t\tКонецЕсли;",
    "        Если Истина Тогда\n            Объект.Записать();\n        КонецЕсли;"),
   ("А\tБ\r\n\r\nАБ\tВ\rABC\tD\n\t", "А   Б\n\nАБ  В\nABC D\n    "),
   ("    уже есть отступы\n\nКод 🦀", "    уже есть отступы\n\nКод 🦀"),
   ("<b>текст</b>\r\n\tстрока", "<b>текст</b>\n    строка"),
   ("{\\rtf1\tтекст}\r", "{\\rtf1  текст}\n"),
   ("", ""),
  ];
  for (original,want) in cases{assert_eq!(preview_text(original).as_ref(),want);}
  let long=format!("{}\tконец","Ж".repeat(10001));
  assert_eq!(preview_text(&long).as_ref(),format!("{}   конец","Ж".repeat(10001)));
  assert!(matches!(preview_text("обычный текст\nбез табуляций"),std::borrow::Cow::Borrowed(_)));
 }
 #[test]fn preview_keeps_original_clipboard_parts_in_both_font_modes(){
  let (path,mut db)=fixture();
  let original="\t\tЗаявкаНаПодработку = Выборка.Заявка;\r\n\t\tОбъект.Статус = Перечисления.Статусы.ВРаботе;\r\n";
  let snapshot=clip(original);assert!(db.save(&snapshot,now_ms()).unwrap());
  let mut a=App::with_path(path.clone(),true,false,false);let key=a.selected_key().unwrap();
  assert_eq!(a.detail.as_ref().unwrap().body,original);
  let expected="        ЗаявкаНаПодработку = Выборка.Заявка;\n        Объект.Статус = Перечисления.Статусы.ВРаботе;\n";
  for mono in [false,true,false]{
   if a.prefs.monospace!=mono{send(&mut a,Message::ToggleMonospace);}
   assert_eq!(a.prefs.monospace,mono);
   let body=&a.detail.as_ref().unwrap().body;
   assert_eq!(body,original);assert_eq!(preview_text(body).as_ref(),expected);
   drop(a.view());
   assert_eq!(Store::readonly(&path).unwrap().unwrap().parts(&key).unwrap(),snapshot.parts);
  }
  drop(a);drop(db);std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
 }
 #[test]fn manager_actions_and_preferences(){
  let (path,mut db)=fixture();let now=now_ms();
  for (i,v) in ["alpha","beta","https://example.invalid/test"].iter().enumerate(){assert!(db.save(&clip(v),now+i as i64).unwrap());}
  let mut dib=vec![0;44];dib[..4].copy_from_slice(&40u32.to_le_bytes());dib[4..8].copy_from_slice(&1i32.to_le_bytes());dib[8..12].copy_from_slice(&1i32.to_le_bytes());dib[12..14].copy_from_slice(&1u16.to_le_bytes());dib[14..16].copy_from_slice(&24u16.to_le_bytes());dib[40..44].copy_from_slice(&[10,20,30,0]);
  let mixed=Snapshot{source:"synthetic.exe".into(),parts:vec![Part::new("unicode","mixed".encode_utf16().flat_map(u16::to_le_bytes).collect()),Part::new("html",b"<b>mixed</b>".to_vec()),Part::new("rtf",br"{\rtf1 mixed}".to_vec()),Part::new("dib",dib)]};
  assert!(db.save(&mixed,now+4).unwrap());
  let mut quick=App::with_path(path.clone(),true,false,true);assert_eq!(quick.chosen.as_deref(),Some("dib"));assert!(quick.preview.is_some());assert_eq!(quick.detail.as_ref().unwrap().image_size,Some((1,1)));assert_eq!(quick.thumbs.len(),1);
  send(&mut quick,Message::Move(1));assert!(quick.preview.is_none());assert!(quick.detail.is_none());send(&mut quick,Message::Move(-1));assert!(quick.preview.is_some());drop(quick);
  let mut a=App::with_path(path.clone(),true,false,false);assert_eq!(a.rows.len(),4);
  send(&mut a,Message::Filter(7));assert_eq!(a.rows.len(),1);
  send(&mut a,Message::Filter(8));assert_eq!(a.rows.len(),1);
  send(&mut a,Message::Format("html".into()));assert!(a.detail.as_ref().unwrap().body.contains("<b>mixed</b>"));
  assert!(!a.prefs.monospace);let body=a.detail.as_ref().unwrap().body.clone();
  send(&mut a,Message::ToggleMonospace);assert!(a.prefs.monospace);assert_eq!(a.detail.as_ref().unwrap().body,body);
  assert!(preferences(&path,false,false).monospace);
  let old:Preferences=serde_json::from_str(r#"{"dark":true,"preview":true,"width":900.0,"height":600.0}"#).unwrap();assert!(!old.monospace);
  send(&mut a,Message::Format("dib".into()));assert!(a.preview.is_some());assert_eq!(a.detail.as_ref().unwrap().image_size,Some((1,1)));assert!(a.detail.as_ref().unwrap().rgba.is_none());
  send(&mut a,Message::Export);let export=std::fs::read_dir(path.parent().unwrap()).unwrap().filter_map(Result::ok).find(|e|e.file_name().to_string_lossy().starts_with("export-")).unwrap();
  let png=std::fs::read(export.path()).unwrap();assert_eq!(&png[16..24],&[0,0,0,1,0,0,0,1]);
  send(&mut a,Message::Filter(6));assert_eq!(a.rows.len(),1);
  send(&mut a,Message::Filter(0));send(&mut a,Message::Query("BETA".into()));assert_eq!(a.rows.len(),1);
  let key=a.selected_key().unwrap();send(&mut a,Message::PinSelected);send(&mut a,Message::FavoriteSelected);
  assert_eq!(a.selected_key(),Some(key));assert!(a.rows[0].pinned&&a.rows[0].favorite);
  send(&mut a,Message::Query(String::new()));send(&mut a,Message::Filter(4));assert_eq!(a.rows.len(),1);
  send(&mut a,Message::Filter(5));assert_eq!(a.rows.len(),1);
  send(&mut a,Message::Filter(0));assert_eq!(a.selected_key(),Some(key));
  assert!(db.save(&clip("new-entry"),now+5).unwrap());send(&mut a,Message::Tick);
  assert_eq!(a.rows.len(),5);assert_eq!(a.selected_key(),Some(key));
  send(&mut a,Message::AskDelete);send(&mut a,Message::Escape);assert_eq!(db.count().unwrap(),5);
  send(&mut a,Message::AskClear(false));send(&mut a,Message::Enter(false));assert_eq!(db.count().unwrap(),1);assert_eq!(a.selected_key(),Some(key));
  a.prefs.dark=false;a.prefs.split=0.61;send(&mut a,Message::TogglePreview);send(&mut a,Message::Resized(iced::Size::new(1000.0,700.0)));send(&mut a,Message::Tick);
  drop(a);let mut reopened=App::with_path(path.clone(),false,false,false);
  assert!(!reopened.show_preview&&reopened.prefs.dark);assert_eq!(reopened.prefs.width,1000.0);assert_eq!(reopened.prefs.height,700.0);assert_eq!(reopened.prefs.split,0.61);assert!(reopened.prefs.monospace);
  send(&mut reopened,Message::AskClear(true));send(&mut reopened,Message::Enter(false));assert_eq!(db.count().unwrap(),0);
  drop(reopened);drop(db);std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
 }
}
