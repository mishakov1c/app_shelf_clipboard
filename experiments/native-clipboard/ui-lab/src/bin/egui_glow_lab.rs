use clipboard_ui_lab::{self as common,Lab,Kind,FILTERS};
use eframe::egui;
struct App{lab:Lab,images:Vec<egui::TextureHandle>}
impl App{fn new(cc:&eframe::CreationContext<'_>)->Self{
 let lab=Lab::new();let images=(0..8).map(|i|cc.egui_ctx.load_texture(format!("fixture-{i}"),egui::ColorImage::from_rgba_unmultiplied([common::THUMB_W,common::THUMB_H],&common::pixels(i)),egui::TextureOptions::LINEAR)).collect();Self{lab,images}
}}
impl eframe::App for App{
 fn update(&mut self,ctx:&egui::Context,_:&mut eframe::Frame){
  let s=&mut self.lab;ctx.set_visuals(if s.dark{egui::Visuals::dark()}else{egui::Visuals::light()});
  egui::CentralPanel::default().show(ctx,|ui|{
   ui.add_space(12.0);ui.horizontal(|ui|{ui.heading("Clipboard history");ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{if ui.button(if s.dark{"Light"}else{"Dark"}).clicked(){s.dark=!s.dark;}});});
   ui.add_space(8.0);if ui.add(egui::TextEdit::singleline(&mut s.query).hint_text("Search history").desired_width(f32::INFINITY)).changed(){s.refresh();}
   ui.add_space(8.0);ui.horizontal(|ui|{for(i,f)in FILTERS.iter().enumerate(){if ui.selectable_label(s.filter==i,*f).clicked(){s.filter=i;s.refresh();}}});
   ui.add_space(8.0);let h=(ui.available_height()-42.0).max(100.0);
   ui.horizontal_top(|ui|{
    egui::Frame::group(ui.style()).show(ui,|ui|{
     ui.set_width(390.0);ui.set_height(h);
     let ids=s.indices().to_vec();
     egui::ScrollArea::vertical().id_salt("history").max_height(h).show_rows(ui,54.0,ids.len(),|ui,range|{
      for n in range{let i=ids[n];let e=&s.rows[i];let res=ui.horizontal(|ui|{
       if e.kind==Kind::Image{ui.add(egui::Image::new(&self.images[e.image]).fit_to_exact_size(egui::vec2(52.0,40.0)));}else{ui.allocate_ui(egui::vec2(52.0,40.0),|ui|{ui.small(e.kind.name());});}
       ui.vertical(|ui|{if ui.selectable_label(s.selected==Some(i),&e.title).clicked(){s.selected=Some(i);}ui.small(e.kind.name());});
      }).response;
      if res.interact(egui::Sense::click()).clicked(){s.selected=Some(i);}
      ui.separator();
      }
     });
    });
    egui::Frame::group(ui.style()).show(ui,|ui|{
     ui.set_width(ui.available_width());ui.set_height(h);
     if let Some(e)=s.selected(){ui.heading(&e.title);ui.add_space(12.0);if e.kind==Kind::Image{ui.add(egui::Image::new(&self.images[e.image]).fit_to_exact_size(egui::vec2(256.0,192.0)));}egui::ScrollArea::vertical().id_salt("detail").show(ui,|ui|{ui.label(&e.body);});}else{ui.heading("No matching entries");}
    });
   });
   ui.horizontal(|ui|{ui.label(s.status());if ui.button("Previous").clicked(){s.go(-1);}if ui.button("Next").clicked(){s.go(1);}});
  });
 }
}
fn main()->eframe::Result{if !common::allowed(){std::process::exit(2);}let options=eframe::NativeOptions{viewport:egui::ViewportBuilder::default().with_inner_size([900.0,600.0]),renderer:eframe::Renderer::Glow,..Default::default()};eframe::run_native(common::TITLE,options,Box::new(|cc|Ok(Box::new(App::new(cc)))))}
