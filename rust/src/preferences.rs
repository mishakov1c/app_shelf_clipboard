//! Small opt-in lab preferences, separate from history. No writes on passive startup.
use std::{path::{Path,PathBuf},fs::{self,OpenOptions},io::{Read,Write},os::windows::fs::MetadataExt};
fn target(db:&Path,name:&str)->Result<PathBuf,String>{
 if !crate::allowed()||!crate::data_path(db)||!matches!(name,"manager.json"|"quick.json"|"settings.json"|"hotkey.json"|"history-hotkey.json"|"privacy.json"|"recording.json"){return Err("Invalid preferences path".into());}
 let p=db.parent().ok_or("Missing directory")?.join(name);
 if let Ok(m)=fs::symlink_metadata(&p){if !m.is_file()||m.file_attributes()&0x400!=0{return Err("Unsafe preferences file".into());}}
 Ok(p)
}
pub fn load<T:serde::de::DeserializeOwned>(db:&Path,name:&str)->Option<T>{
 let p=target(db,name).ok()?;let f=fs::File::open(p).ok()?;
 if f.metadata().ok()?.len()>4096{return None;}
 let mut b=Vec::new();f.take(4097).read_to_end(&mut b).ok()?;if b.len()>4096{return None;}serde_json::from_slice(&b).ok()
}
pub fn save<T:serde::Serialize>(db:&Path,name:&str,value:&T)->Result<(),String>{
 let p=target(db,name)?;let b=serde_json::to_vec(value).map_err(|_|"Preferences encoding")?;
 if b.len()>4096{return Err("Preferences too large".into());}
 fs::create_dir_all(p.parent().ok_or("Missing directory")?).map_err(|_|"Preferences directory")?;
 let p=target(db,name)?;
 let tmp=p.with_extension(format!("{}.tmp",std::process::id()));
 let mut f=OpenOptions::new().write(true).create_new(true).open(&tmp).map_err(|_|"Preferences temporary file")?;
 let result=(||{f.write_all(&b)?;f.sync_all()?;drop(f);fs::rename(&tmp,&p)})();
 if result.is_err(){let _=fs::remove_file(&tmp);return Err("Preferences write failed".into());}Ok(())
}

// A manual pause persists until explicit Resume. Missing preference means enabled.
pub fn paused(db:&Path)->Result<bool,String>{let p=target(db,"recording.json")?;match fs::symlink_metadata(p){Err(e) if e.kind()==std::io::ErrorKind::NotFound=>Ok(false),Err(_)=>Err("Recording preference unavailable".into()),Ok(_)=>load::<bool>(db,"recording.json").ok_or_else(||"Invalid recording preference".into())}}
