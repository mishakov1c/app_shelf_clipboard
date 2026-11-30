use clipboard_ui_lab::{self as common,Lab,Kind};
use slint::{ComponentHandle,Image,ModelRc,SharedPixelBuffer,Rgba8Pixel,VecModel};
use std::{cell::RefCell,rc::Rc};
slint::slint!{
 import { Button, LineEdit, ListView } from "std-widgets.slint";
 export struct Item { index:int, title:string, kind:string, thumbnail:image, has-image:bool }
 export component History inherits Window {
  title:"Clipboard UI Lab"; width:900px; height:600px; min-width:760px; min-height:480px;
  in-out property <bool> dark:true;
  in-out property <[Item]> entries;
  in-out property <string> query;
  in-out property <string> status;
  in-out property <string> heading;
  in-out property <string> body;
  in-out property <image> preview;
  in-out property <bool> has-preview;
  in-out property <int> selected:-1;
  property <color> bg:dark?#111827:#f1f5f9;
  property <color> panel:dark?#1e293b:#ffffff;
  property <color> ink:dark?#e2e8f0:#172033;
  property <color> muted:dark?#a3b5cd:#52647a;
  background:bg;
  callback search(string); callback filter(int); callback choose(int); callback page(int); callback toggle-theme();
  VerticalLayout { padding:20px; spacing:10px;
   HorizontalLayout { spacing:10px;
    Text { text:"Clipboard history"; color:root.ink; font-size:24px; font-weight:700; vertical-alignment:center; }
    Button { text:root.dark?"Light":"Dark"; clicked=>{root.toggle-theme();} }
   }
   LineEdit { placeholder-text:"Search history"; text <=> root.query; edited=>{root.search(self.text);} }
   HorizontalLayout { spacing:8px;
    Button{text:"All";clicked=>{root.filter(0);}}
    Button{text:"Text";clicked=>{root.filter(1);}}
    Button{text:"Images";clicked=>{root.filter(2);}}
    Button{text:"Files";clicked=>{root.filter(3);}}
   }
   HorizontalLayout { spacing:12px; vertical-stretch:1;
    Rectangle { width:390px; border-radius:9px; background:root.panel;
     ListView { x:6px;y:6px;width:parent.width-12px;height:parent.height-12px;
      for entry in root.entries: Rectangle { height:54px; border-radius:6px; background:entry.index==root.selected?(root.dark?#324765:#dbeafe):transparent;
       HorizontalLayout{padding:6px;spacing:8px;
        Rectangle{width:52px;height:40px;background:root.bg;border-radius:4px;
         if entry.has-image: Image {source:entry.thumbnail;width:parent.width;height:parent.height;image-fit:contain;}
         if !entry.has-image: Text{text:entry.kind;color:root.muted;font-size:11px;horizontal-alignment:center;vertical-alignment:center;}
        }
        VerticalLayout{spacing:3px;
         Text{text:entry.title;color:root.ink;font-size:15px;overflow:elide;}
         Text{text:entry.kind;color:root.muted;font-size:11px;}
        }
       }
       TouchArea { clicked=>{root.choose(entry.index);} }
      }
     }
    }
    Rectangle { border-radius:9px;background:root.panel;horizontal-stretch:1;
     VerticalLayout{padding:16px;spacing:12px;
      Text{text:root.heading;color:root.ink;font-size:20px;font-weight:600;overflow:elide;}
      if root.has-preview: Image{source:root.preview;height:192px;image-fit:contain;}
      Text{text:root.body;color:root.muted;wrap:word-wrap;vertical-stretch:1;overflow:elide;}
     }
    }
   }
   HorizontalLayout{spacing:8px;
    Text{text:root.status;color:root.muted;vertical-alignment:center;}
    Button{text:"Previous";clicked=>{root.page(-1);}}
    Button{text:"Next";clicked=>{root.page(1);}}
   }
  }
 }
}
fn refresh(ui:&History,s:&Lab,images:&[Image]){
 let rows=s.indices().iter().map(|&i|{let e=&s.rows[i];Item{index:i as i32,title:e.title.clone().into(),kind:e.kind.name().into(),thumbnail:images[e.image].clone(),has_image:e.kind==Kind::Image}}).collect::<Vec<_>>();
 ui.set_entries(ModelRc::new(VecModel::from(rows)));ui.set_status(s.status().into());ui.set_dark(s.dark);
 detail(ui,s,images);
}
fn detail(ui:&History,s:&Lab,images:&[Image]){
 ui.set_selected(s.selected.map(|i|i as i32).unwrap_or(-1));
 if let Some(e)=s.selected(){ui.set_heading(e.title.clone().into());ui.set_body(e.body.clone().into());ui.set_preview(images[e.image].clone());ui.set_has_preview(e.kind==Kind::Image);}
 else{ui.set_heading("No matching entries".into());ui.set_body("".into());ui.set_has_preview(false);}
}
fn main()->Result<(),slint::PlatformError>{
 if !common::allowed(){std::process::exit(2);}
 std::env::set_var("SLINT_BACKEND","winit-software");
 let ui=History::new()?;let state=Rc::new(RefCell::new(Lab::new()));
 let images=Rc::new((0..8).map(|i|Image::from_rgba8(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(&common::pixels(i),common::THUMB_W as u32,common::THUMB_H as u32))).collect::<Vec<_>>());
 ui.set_query(state.borrow().query.clone().into());refresh(&ui,&state.borrow(),&images);
 macro_rules! bind{($method:ident,$arg:ident,$change:expr,$refresh:ident)=>{
  let weak=ui.as_weak();let state=state.clone();let images=images.clone();
  ui.$method(move|$arg|{let mut s=state.borrow_mut();($change)(&mut s,$arg);if let Some(ui)=weak.upgrade(){$refresh(&ui,&s,&images);}});
 }}
 bind!(on_search,q,|s:&mut Lab,q:slint::SharedString|{s.query=q.to_string();s.refresh();},refresh);
 bind!(on_filter,f,|s:&mut Lab,f:i32|{s.filter=f as usize;s.refresh();},refresh);
 bind!(on_choose,i,|s:&mut Lab,i:i32|{s.selected=Some(i as usize);},detail);
 bind!(on_page,d,|s:&mut Lab,d:i32|s.go(d),refresh);
 {let weak=ui.as_weak();let state=state.clone();ui.on_toggle_theme(move||{let mut s=state.borrow_mut();s.dark=!s.dark;if let Some(ui)=weak.upgrade(){ui.set_dark(s.dark);}});}
 ui.run()
}
