//! Stage 5A: transactional, bounded storage. No clipboard APIs.
use rusqlite::{params,Connection,OpenFlags,OptionalExtension,TransactionBehavior};
use sha2::{Digest,Sha256};
use std::{path::Path,time::Duration};
pub const MAX_ITEM:usize=20*1024*1024;
pub const MAX_COUNT:i64=5000;
pub const MAX_PAYLOAD:i64=240*1024*1024;
const MAX_PAGES:i64=63488;
const DAY:i64=86400000;
#[derive(Debug,Clone,Copy,PartialEq,Eq)]pub enum Error{Sql(i32),Invalid,Schema,Integrity}
impl std::fmt::Display for Error{fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result{match self{Self::Sql(n)=>write!(f,"SQLite error {n}"),Self::Invalid=>f.write_str("Invalid history item"),Self::Schema=>f.write_str("Unsupported history schema"),Self::Integrity=>f.write_str("History integrity check failed")}}}
impl From<rusqlite::Error> for Error{fn from(e:rusqlite::Error)->Self{match e{rusqlite::Error::SqliteFailure(code,_)=>Self::Sql(code.extended_code&255),_=>Self::Integrity}}}
type Result<T>=std::result::Result<T,Error>;
#[derive(Clone,Debug,PartialEq,Eq)]pub struct Part{pub format:String,pub data:Vec<u8>}
impl Part{pub fn new(format:&str,data:Vec<u8>)->Self{Self{format:format.into(),data}}}
#[derive(Clone,Debug,PartialEq,Eq)]pub struct Snapshot{pub source:String,pub parts:Vec<Part>}
pub fn now_ms()->i64{std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis().min(i64::MAX as u128) as i64}
fn flag(f:&str)->i64{match f{"unicode"=>1,"html"=>2,"rtf"=>4,"png"|"dib"|"dibv5"=>8,"files"=>16,_=>0}}
pub fn encode(s:&Snapshot)->Result<Vec<u8>>{
 if s.source.encode_utf16().count()>260||!(1..=8).contains(&s.parts.len()){return Err(Error::Invalid);}
 let mut p=s.parts.iter().collect::<Vec<_>>();p.sort_by(|a,b|a.format.cmp(&b.format));
 let mut size=4usize;let mut previous="";
 for part in &p{
  if flag(&part.format)==0||part.format==previous||part.data.is_empty(){return Err(Error::Invalid);}
  previous=&part.format;
  // Conservative overhead bound matching the WPF validation before serialization.
  size=size.checked_add(5+part.format.len()+4).and_then(|n|n.checked_add(part.data.len())).ok_or(Error::Invalid)?;
  if size>MAX_ITEM{return Err(Error::Invalid);}
 }
 let mut out=Vec::with_capacity(size);out.extend_from_slice(&(p.len() as u32).to_le_bytes());
 for part in p{out.push(part.format.len() as u8);out.extend_from_slice(part.format.as_bytes());out.extend_from_slice(&(part.data.len() as u32).to_le_bytes());out.extend_from_slice(&part.data);}
 Ok(out)
}
fn take<'a>(b:&mut &'a[u8],n:usize)->Result<&'a[u8]>{if n>b.len(){return Err(Error::Integrity);}let (a,rest)=b.split_at(n);*b=rest;Ok(a)}
fn u32le(b:&mut &[u8])->Result<usize>{Ok(u32::from_le_bytes(take(b,4)?.try_into().unwrap()) as usize)}
pub fn decode(mut b:&[u8])->Result<Vec<Part>>{
 if b.len()>MAX_ITEM{return Err(Error::Integrity);}
 let n=u32le(&mut b)?;if !(1..=8).contains(&n){return Err(Error::Integrity);}
 let mut out:Vec<Part>=Vec::new();
 for _ in 0..n{
  let len=take(&mut b,1)?[0] as usize;if !(1..=16).contains(&len){return Err(Error::Integrity);}
  let f=std::str::from_utf8(take(&mut b,len)?).map_err(|_|Error::Integrity)?;
  if flag(f)==0||out.iter().any(|p|p.format==f){return Err(Error::Integrity);}
  let len=u32le(&mut b)?;if len==0{return Err(Error::Integrity);}
  out.push(Part::new(f,take(&mut b,len)?.to_vec()));
 }
 if !b.is_empty(){return Err(Error::Integrity);}Ok(out)
}
pub fn digest(b:&[u8])->[u8;32]{Sha256::digest(b).into()}
pub fn text_part(p:&Part)->Result<Option<String>>{Ok(match p.format.as_str(){
 "unicode"=>{if p.data.len()%2!=0{return Err(Error::Invalid);}Some(String::from_utf16_lossy(&p.data.chunks_exact(2).map(|c|u16::from_le_bytes([c[0],c[1]])).collect::<Vec<_>>()))},
 "html"|"rtf"=>Some(String::from_utf8_lossy(&p.data).into_owned()),
 "files"=>Some(serde_json::from_slice::<Vec<String>>(&p.data).map_err(|_|Error::Invalid)?.join("\r\n")),
 _=>None
})}
fn describe(parts:&[Part])->Result<(String,i64)>{
 let mut flags=parts.iter().fold(0,|f,p|f|flag(&p.format));
 let p=["unicode","files","html","rtf"].iter().find_map(|f|parts.iter().find(|p|p.format==*f));
 let text=if let Some(p)=p{text_part(p)?.unwrap_or_default()}else{String::new()};
 // Basic HTTP(S) link detection; strict URI parity is deferred.
 if p.is_some_and(|p|p.format=="unicode")&&text.encode_utf16().count()<=4096{
  let t=text.trim();let low=t.to_ascii_lowercase();if let Some(rest)=low.strip_prefix("https://").or_else(||low.strip_prefix("http://")){if !rest.is_empty()&&!rest.starts_with('/')&&!rest.chars().any(char::is_whitespace){flags|=32;}}
 }
 let mut summary=String::new();let mut units=0;
 for c in text.chars(){if units+c.len_utf16()>512{break;}units+=c.len_utf16();summary.push(if c.is_control(){' '}else{c});}
 Ok((summary,flags))
}
#[derive(Clone,Copy)]pub struct Limits{pub count:i64,pub bytes:i64,pub days:i64}
impl Default for Limits{fn default()->Self{Self{count:MAX_COUNT,bytes:MAX_PAYLOAD,days:30}}}
pub struct Store{db:Connection,limits:Limits}
#[derive(Debug)]pub struct Metadata{pub id:i64,pub key:[u8;32],pub source:String,pub captured:i64,pub bytes:i64,pub pinned:bool,pub favorite:bool,pub summary:String,pub formats:i64}
impl Store{
 pub fn open(path:&Path,limits:Limits)->Result<Self>{
  if !(1..=MAX_COUNT).contains(&limits.count)||!(1..=MAX_PAYLOAD).contains(&limits.bytes)||!(1..=36500).contains(&limits.days){return Err(Error::Invalid);}
  let db=Connection::open(path)?;db.busy_timeout(Duration::from_millis(500))?;
  let version:i64=db.query_row("PRAGMA user_version",[],|r|r.get(0))?;
  if !(0..=2).contains(&version){return Err(Error::Schema);}
  db.execute_batch("PRAGMA journal_mode=DELETE; PRAGMA page_size=4096; PRAGMA secure_delete=ON;")?;
  let page:i64=db.query_row("PRAGMA page_size",[],|r|r.get(0))?;
  let pages:i64=db.query_row("PRAGMA max_page_count=63488",[],|r|r.get(0))?;
  if page!=4096||pages!=MAX_PAGES{return Err(Error::Schema);}
  let mut s=Self{db,limits};s.upgrade()?;Ok(s)
 }
 pub(crate) fn existing_writer(path:&Path)->Result<Self>{
  let db=Connection::open_with_flags(path,OpenFlags::SQLITE_OPEN_READ_WRITE)?;
  db.busy_timeout(Duration::from_millis(500))?;
  if db.query_row("PRAGMA user_version",[],|r|r.get::<_,i64>(0))?!=2{return Err(Error::Schema);}
  db.execute_batch("PRAGMA secure_delete=ON;")?;
  Ok(Self{db,limits:Limits::default()})
 }
 pub fn readonly(path:&Path)->Result<Option<Self>>{
  if !path.exists(){return Ok(None);}
  let db=Connection::open_with_flags(path,OpenFlags::SQLITE_OPEN_READ_ONLY)?;
  db.busy_timeout(Duration::from_millis(500))?;
  if db.query_row("PRAGMA user_version",[],|r|r.get::<_,i64>(0))?!=2{return Err(Error::Schema);}
  Ok(Some(Self{db,limits:Limits::default()}))
 }
 fn upgrade(&mut self)->Result<()>{
  let tx=self.db.transaction_with_behavior(TransactionBehavior::Immediate)?;
  let v:i64=tx.query_row("PRAGMA user_version",[],|r|r.get(0))?;
  match v{
   0=>tx.execute_batch("CREATE TABLE history(id INTEGER PRIMARY KEY,digest BLOB NOT NULL UNIQUE,source TEXT NOT NULL,captured INTEGER NOT NULL,payload BLOB NOT NULL,bytes INTEGER NOT NULL,pinned INTEGER NOT NULL DEFAULT 0 CHECK(pinned IN(0,1)),favorite INTEGER NOT NULL DEFAULT 0 CHECK(favorite IN(0,1)),summary TEXT NOT NULL DEFAULT '',formats INTEGER NOT NULL DEFAULT 0); CREATE INDEX history_age ON history(pinned,captured,id);")?,
   1=>{
    tx.execute_batch("ALTER TABLE history ADD COLUMN favorite INTEGER NOT NULL DEFAULT 0 CHECK(favorite IN(0,1)); ALTER TABLE history ADD COLUMN summary TEXT NOT NULL DEFAULT ''; ALTER TABLE history ADD COLUMN formats INTEGER NOT NULL DEFAULT 0;")?;
    let mut last=i64::MIN;
    loop{
     let next=tx.query_row("SELECT id,payload,digest,bytes FROM history WHERE id>?1 ORDER BY id LIMIT 1",[last],|r|Ok((r.get::<_,i64>(0)?,r.get::<_,Vec<u8>>(1)?,r.get::<_,Vec<u8>>(2)?,r.get::<_,i64>(3)?))).optional()?;
     let Some((id,payload,key,bytes))=next else{break;};
     if bytes!=payload.len() as i64||key.as_slice()!=digest(&payload){return Err(Error::Integrity);}
     let (summary,formats)=describe(&decode(&payload)?)?;
     tx.execute("UPDATE history SET summary=?1,formats=?2 WHERE id=?3",params![summary,formats,id])?;last=id;
    }
   },
   2=>{},
   _=>return Err(Error::Schema)
  }
  tx.execute_batch("PRAGMA user_version=2;")?;tx.commit()?;Ok(())
 }
 pub fn revision(&self)->Result<i64>{Ok(self.db.query_row("PRAGMA data_version",[],|r|r.get(0))?)}
 pub fn count(&self)->Result<i64>{Ok(self.db.query_row("SELECT COUNT(*) FROM history",[],|r|r.get(0))?)}
 pub fn maintain(&mut self,now:i64)->Result<()>{
  let tx=self.db.transaction_with_behavior(TransactionBehavior::Immediate)?;
  tx.execute("DELETE FROM history WHERE pinned=0 AND captured<?1",[now.saturating_sub(self.limits.days*DAY)])?;
  tx.commit()?;Ok(())
 }
 pub fn save(&mut self,clip:&Snapshot,now:i64)->Result<bool>{Ok(self.save_outcome(clip,now)?.is_some())}
 pub fn save_outcome(&mut self,clip:&Snapshot,now:i64)->Result<Option<bool>>{
  let payload=encode(clip)?;let size=payload.len() as i64;let key=digest(&payload);
  if size>self.limits.bytes{return Ok(None);}
  let (summary,formats)=describe(&clip.parts)?;
  let tx=self.db.transaction_with_behavior(TransactionBehavior::Immediate)?;
  tx.execute("DELETE FROM history WHERE pinned=0 AND captured<?1",[now.saturating_sub(self.limits.days*DAY)])?;
  if tx.execute("UPDATE history SET captured=?1,source=?2 WHERE digest=?3",params![now,clip.source,&key[..]])?>0{tx.commit()?;return Ok(Some(false));}
  let (mut count,mut bytes):(i64,i64)=tx.query_row("SELECT COUNT(*),COALESCE(SUM(bytes),0) FROM history",[],|r|Ok((r.get(0)?,r.get(1)?)))?;
  while count>=self.limits.count||bytes+size>self.limits.bytes{
   let oldest=tx.query_row("SELECT id,bytes FROM history WHERE pinned=0 ORDER BY captured,id LIMIT 1",[],|r|Ok((r.get::<_,i64>(0)?,r.get::<_,i64>(1)?))).optional()?;
   let Some((id,n))=oldest else{return Ok(None);}; // Transaction drop rolls back pruning and eviction.
   tx.execute("DELETE FROM history WHERE id=?1",[id])?;count-=1;bytes-=n;
  }
  tx.execute("INSERT INTO history(digest,source,captured,payload,bytes,summary,formats) VALUES(?1,?2,?3,?4,?5,?6,?7)",params![&key[..],clip.source,now,payload,size,summary,formats])?;
  tx.commit()?;Ok(Some(true))
 }
 pub fn read(&self,key:&[u8;32])->Result<Option<Vec<Part>>>{
  let row=self.db.query_row("SELECT payload,bytes FROM history WHERE digest=?1",[&key[..]],|r|Ok((r.get::<_,Vec<u8>>(0)?,r.get::<_,i64>(1)?))).optional()?;
  let Some((payload,size))=row else{return Ok(None);};
  if size!=payload.len() as i64||digest(&payload)!=*key{return Err(Error::Integrity);}
  Ok(Some(decode(&payload)?))
 }
 pub fn read_id(&self,id:i64)->Result<Option<Vec<Part>>>{
  let key=self.db.query_row("SELECT digest FROM history WHERE id=?1",[id],|r|r.get::<_,Vec<u8>>(0)).optional()?;
  match key{Some(k)=>self.read(&k.try_into().map_err(|_|Error::Integrity)?),None=>Ok(None)}
 }
 pub fn list(&self,query:&str,filter:i64,favorites:bool,pinned:bool)->Result<Vec<Metadata>>{
  self.list_bounded(query,filter,favorites,pinned,-1)
 }
 // The unfiltered manager needs only the first page and a count at startup.
 // Keep both reads in the same SQLite snapshot even while the host is recording.
 pub(crate) fn first_page(&self,limit:usize)->Result<(Vec<Metadata>,usize)>{
  let tx=self.db.unchecked_transaction()?;
  let total=usize::try_from(self.count()?).map_err(|_|Error::Integrity)?;
  let rows=self.list_bounded("",0,false,false,i64::try_from(limit).map_err(|_|Error::Invalid)?)?;
  tx.commit()?;
  Ok((rows,total))
 }
 fn list_bounded(&self,query:&str,filter:i64,favorites:bool,pinned:bool,limit:i64)->Result<Vec<Metadata>>{
  let mut stmt=self.db.prepare("SELECT id,digest,source,captured,bytes,pinned,favorite,summary,formats FROM history WHERE (?1=0 OR (formats & ?1)<>0) AND (?2=0 OR favorite=1) AND (?3=0 OR pinned=1) ORDER BY pinned DESC,captured DESC,id DESC LIMIT ?4")?;
  let rows=stmt.query_map(params![filter,favorites,pinned,limit],|r|{
   let key:Vec<u8>=r.get(1)?;let key=key.try_into().map_err(|_|rusqlite::Error::InvalidQuery)?;
   Ok(Metadata{id:r.get(0)?,key,source:r.get(2)?,captured:r.get(3)?,bytes:r.get(4)?,pinned:r.get(5)?,favorite:r.get(6)?,summary:r.get(7)?,formats:r.get(8)?})
  })?.collect::<std::result::Result<Vec<_>,_>>()?;
  drop(stmt);
  if query.is_empty(){return Ok(rows);}
  let q=query.to_lowercase();let mut matches=Vec::new();
  for r in rows{
   let mut found=r.summary.to_lowercase().contains(&q)||r.source.to_lowercase().contains(&q);
   if !found&&r.formats&23!=0{if let Some(parts)=self.read(&r.key)?{for p in parts{if text_part(&p)?.is_some_and(|t|t.to_lowercase().contains(&q)){found=true;break;}}}}
   if found{matches.push(r);}
  }
   Ok(matches)
  }
   // Read only small format headers; skip all payload bytes through SQLite's read-only BLOB handle.
  // This is presentation metadata, not a replacement for digest validation in read()/restore.
   pub fn format_names(&self,key:&[u8;32])->Result<Vec<String>>{
    use std::io::{Read,Seek,SeekFrom};
    // Keep the digest lookup and BLOB open in one read snapshot: row IDs can be reused after eviction.
    let tx=self.db.unchecked_transaction()?;
    let row=tx.query_row("SELECT id,bytes FROM history WHERE digest=?1",[&key[..]],|r|Ok((r.get::<_,i64>(0)?,r.get::<_,i64>(1)?))).optional()?;
   let Some((id,size))=row else{return Err(Error::Integrity);};
    let mut blob=tx.blob_open(rusqlite::DatabaseName::Main,"history","payload",id,true)?;
   if size<4||size as usize>MAX_ITEM||blob.len()!=size as usize{return Err(Error::Integrity);}
   let mut count=[0;4];blob.read_exact(&mut count).map_err(|_|Error::Integrity)?;
   let count=u32::from_le_bytes(count);if !(1..=8).contains(&count){return Err(Error::Integrity);}
   let mut names=Vec::new();
   for _ in 0..count{
    let mut len=[0;1];blob.read_exact(&mut len).map_err(|_|Error::Integrity)?;let len=len[0] as usize;
    if !(1..=16).contains(&len){return Err(Error::Integrity);}
    let mut name=vec![0;len];blob.read_exact(&mut name).map_err(|_|Error::Integrity)?;
    let name=String::from_utf8(name).map_err(|_|Error::Integrity)?;
    if flag(&name)==0||names.contains(&name){return Err(Error::Integrity);}
    let mut length=[0;4];blob.read_exact(&mut length).map_err(|_|Error::Integrity)?;
    let length=u32::from_le_bytes(length) as u64;if length==0{return Err(Error::Integrity);}
    let next=blob.stream_position().map_err(|_|Error::Integrity)?.checked_add(length).ok_or(Error::Integrity)?;
    if next>size as u64{return Err(Error::Integrity);}
    blob.seek(SeekFrom::Start(next)).map_err(|_|Error::Integrity)?;names.push(name);
   }
   if blob.stream_position().map_err(|_|Error::Integrity)?!=size as u64{return Err(Error::Integrity);}
    Ok(names)
   }
 pub fn set_flag(&mut self,key:&[u8;32],pin:bool,value:bool)->Result<()>{
  let sql=if pin{"UPDATE history SET pinned=?1 WHERE digest=?2"}else{"UPDATE history SET favorite=?1 WHERE digest=?2"};
  self.db.execute(sql,params![value,&key[..]])?;Ok(())
 }
 pub fn delete(&mut self,key:&[u8;32])->Result<()>{self.db.execute("DELETE FROM history WHERE digest=?1",[&key[..]])?;Ok(())}
 pub fn clear(&mut self,include_pinned:bool)->Result<()>{self.db.execute(if include_pinned{"DELETE FROM history"}else{"DELETE FROM history WHERE pinned=0"},[])?;Ok(())}
 // CI-only bulk fixture preparation. Ordinary Save and its per-item transactions are unchanged.
 pub(crate) fn seed_text_lab(&mut self,clips:impl IntoIterator<Item=Snapshot>,now:i64)->Result<()>{
  if !crate::allowed(){return Err(Error::Invalid);}
  self.seed_text_transaction(clips,now)
 }
 fn seed_text_transaction(&mut self,clips:impl IntoIterator<Item=Snapshot>,now:i64)->Result<()>{
  let tx=self.db.transaction_with_behavior(TransactionBehavior::Immediate)?;
  tx.execute("DELETE FROM history WHERE formats=1 AND pinned=0",[])?;
  let (mut count,mut bytes):(i64,i64)=tx.query_row("SELECT COUNT(*),COALESCE(SUM(bytes),0) FROM history",[],|r|Ok((r.get(0)?,r.get(1)?)))?;
  {
   let mut insert=tx.prepare("INSERT INTO history(digest,source,captured,payload,bytes,summary,formats) VALUES(?1,?2,?3,?4,?5,?6,?7)")?;
   for clip in clips{
    if clip.source!="synthetic.exe"||clip.parts.len()!=1||clip.parts[0].format!="unicode"{return Err(Error::Invalid);}
    let payload=encode(&clip)?;let size=payload.len() as i64;let key=digest(&payload);let (summary,formats)=describe(&clip.parts)?;
    if formats!=1||count>=self.limits.count||bytes+size>self.limits.bytes{return Err(Error::Invalid);}
    insert.execute(params![&key[..],clip.source,now,payload,size,summary,formats])?;
    count+=1;bytes+=size;
   }
  }
  tx.commit()?;Ok(())
 }
}

// Manual cleanup is independent of Limits::days and automatic maintenance.
// Keep only a non-serializable comparison token and counts in memory; no text,
// source, payload, per-clip IDs or hashes are exposed to the UI or logs.
#[derive(PartialEq, Eq)]
pub struct CleanupPlan {
    days: u8,
    remove: usize,
    keep: usize,
    token: [u8; 32],
}

impl CleanupPlan {
    pub fn days(&self) -> u8 { self.days }
    pub fn remove(&self) -> usize { self.remove }
    pub fn keep(&self) -> usize { self.keep }
    pub(crate) fn empty(days: u8) -> Result<Self> {
        if !matches!(days, 7 | 14 | 30) { return Err(Error::Invalid); }
        Ok(Self { days, remove: 0, keep: 0, token: [0; 32] })
    }
}

// One SELECT gives the preview a consistent snapshot, including protected
// entries and every page/filter. PRAGMA data_version is connection-local and
// cannot compare the read-only preview with a subsequent, separate writer.
fn cleanup_plan(db: &Connection, days: u8, now: i64) -> Result<CleanupPlan> {
    let mut plan = CleanupPlan::empty(days)?;
    let cutoff = now.saturating_sub(i64::from(days) * DAY);
    let mut token = Sha256::new();
    let mut query = db.prepare("SELECT id, digest, captured, pinned, favorite FROM history ORDER BY id")?;
    let mut rows = query.query([])?;
    while let Some(row) = rows.next()? {
        let id: i64 = row.get(0)?;
        let key = row.get_ref(1)?.as_blob().map_err(|_| Error::Integrity)?;
        let captured: i64 = row.get(2)?;
        let pinned: u8 = row.get(3)?;
        let favorite: u8 = row.get(4)?;
        if key.len() != 32 || pinned > 1 || favorite > 1 || plan.keep + plan.remove >= MAX_COUNT as usize {
            return Err(Error::Integrity);
        }
        let eligible = pinned == 0 && favorite == 0 && captured < cutoff;
        if eligible { plan.remove += 1; } else { plan.keep += 1; }
        token.update(id.to_le_bytes());
        token.update(key);
        token.update(captured.to_le_bytes());
        token.update([pinned, favorite, eligible as u8]);
    }
    plan.token = token.finalize().into();
    Ok(plan)
}

impl Store {
    pub(crate) fn preview_cleanup(&self, days: u8, now: i64) -> Result<CleanupPlan> {
        cleanup_plan(&self.db, days, now)
    }

    // Some(plan) means the reviewed snapshot changed: nothing was removed.
    // Never hold the write lock while the user is deciding.
    pub(crate) fn confirm_cleanup(&mut self, reviewed: &CleanupPlan, now: i64) -> Result<Option<CleanupPlan>> {
        if reviewed.remove == 0 { return Err(Error::Invalid); }
        let tx = self.db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let current = cleanup_plan(&tx, reviewed.days, now)?;
        if current != *reviewed { return Ok(Some(current)); }
        let before = tx.total_changes();
        let cutoff = now.saturating_sub(i64::from(reviewed.days) * DAY);
        let removed = tx.execute(
            "DELETE FROM history WHERE pinned=0 AND favorite=0 AND captured < ?1",
            [cutoff],
        )?;
        let kept: i64 = tx.query_row("SELECT COUNT(*) FROM history", [], |row| row.get(0))?;
        if removed != reviewed.remove || kept != reviewed.keep as i64 || tx.total_changes() - before != removed as u64 {
            return Err(Error::Integrity);
        }
        tx.commit()?;
        Ok(None)
    }
}

#[cfg(test)]
mod tests{
 use super::*;
 use std::{path::PathBuf,sync::atomic::{AtomicUsize,Ordering},time::Instant};
 static NEXT:AtomicUsize=AtomicUsize::new(0);
 struct Temp(PathBuf);
 impl Temp{fn new()->Self{let p=std::env::temp_dir().join(format!("app-shelf-store-{}-{}-{}",std::process::id(),now_ms(),NEXT.fetch_add(1,Ordering::Relaxed)));std::fs::create_dir(&p).unwrap();Self(p)}fn path(&self)->PathBuf{self.0.join("lab-history.sqlite")}}
 impl Drop for Temp{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
 fn text(t:&str)->Snapshot{Snapshot{source:"synthetic.exe".into(),parts:vec![Part::new("unicode",t.encode_utf16().flat_map(u16::to_le_bytes).collect())]}}
 fn key(s:&Snapshot)->[u8;32]{digest(&encode(s).unwrap())}
 fn integrity(s:&Store){assert_eq!(s.db.query_row("PRAGMA integrity_check",[],|r|r.get::<_,String>(0)).unwrap(),"ok");}
 fn make(t:&Temp,count:i64,bytes:i64)->Store{Store::open(&t.path(),Limits{count,bytes,days:30}).unwrap()}
 #[test]
 fn manual_cleanup_thresholds_protection_and_no_side_effects() {
     for days in [7u8,14,30] {
         let t = Temp::new();
         let mut s = make(&t,MAX_COUNT,MAX_PAYLOAD);
         let now = 100 * DAY;
         let cutoff = now - i64::from(days)*DAY;
         for (value,time) in [("old",cutoff-1),("favorite",cutoff-1),("pinned",cutoff-1),
                              ("both",cutoff-1),("boundary",cutoff),("young",cutoff+1)] {
             s.save(&text(value),time).unwrap();
         }
         for v in ["pinned","both"] { s.set_flag(&key(&text(v)),true,true).unwrap(); }
         for v in ["favorite","both"] { s.set_flag(&key(&text(v)),false,true).unwrap(); }
         let original = std::fs::read(t.path()).unwrap();
         let reader = Store::readonly(&t.path()).unwrap().unwrap();
         for bad in [0,1,13,15,31,255] { assert!(matches!(reader.preview_cleanup(bad,now),Err(Error::Invalid))); }
         let plan = reader.preview_cleanup(days,now).unwrap();
         assert_eq!((plan.days(),plan.remove(),plan.keep()),(days,1,5));
         assert_eq!(std::fs::read(t.path()).unwrap(),original);
         let mut writer = Store::existing_writer(&t.path()).unwrap();
         assert!(writer.confirm_cleanup(&plan,now).unwrap().is_none());
         assert!(s.read(&key(&text("old"))).unwrap().is_none());
         for v in ["favorite","pinned","both","boundary","young"] {
             assert_eq!(s.read(&key(&text(v))).unwrap().unwrap(),text(v).parts);
         }
         let empty = writer.confirm_cleanup(&plan,now).unwrap().unwrap();
         assert_eq!((empty.remove(),empty.keep()),(0,5));
         assert!(matches!(writer.confirm_cleanup(&empty,now),Err(Error::Invalid)));
         assert_eq!(s.limits.days,30);
         integrity(&s);
     }
 }

 #[test]
 fn manual_cleanup_races_recheck_identity_not_just_counts() {
     let t = Temp::new();
     let mut capture = make(&t,MAX_COUNT,MAX_PAYLOAD);
     let now = 100*DAY;
     for v in ["alpha","beta","gamma"] { capture.save(&text(v),now-15*DAY).unwrap(); }
     capture.set_flag(&key(&text("beta")),false,true).unwrap();
     let mut manager = Store::existing_writer(&t.path()).unwrap();
     let p = manager.preview_cleanup(14,now).unwrap();
     // Swap the favorite: counts stay exactly the same, deletion set differs.
     capture.set_flag(&key(&text("alpha")),false,true).unwrap();
     capture.set_flag(&key(&text("beta")),false,false).unwrap();
     let q = manager.confirm_cleanup(&p,now).unwrap().unwrap();
     assert_eq!((q.remove(),q.keep()),(2,1));
     assert_eq!(capture.count().unwrap(),3);
     capture.set_flag(&key(&text("beta")),true,true).unwrap();
     let r = manager.confirm_cleanup(&q,now).unwrap().unwrap();
     assert_eq!((r.remove(),r.keep()),(1,2));
     capture.save(&text("new"),now).unwrap();
     let a = manager.confirm_cleanup(&r,now).unwrap().unwrap();
     assert_eq!((a.remove(),a.keep()),(1,3));
     capture.save(&text("gamma"),now).unwrap(); // dedup refresh makes it recent
     let b = manager.confirm_cleanup(&a,now).unwrap().unwrap();
     assert_eq!((b.remove(),b.keep()),(0,4));
     assert_eq!(capture.count().unwrap(),4);
     capture.save(&text("old"),now-15*DAY).unwrap();
     capture.save(&text("threshold"),now-14*DAY).unwrap();
     let c = manager.preview_cleanup(14,now).unwrap();
     let d = manager.confirm_cleanup(&c,now+1).unwrap().unwrap();
     assert_eq!((c.remove(),d.remove(),capture.count().unwrap()),(1,2,6));
     assert!(manager.confirm_cleanup(&d,now+2).unwrap().is_none());
     assert_eq!(capture.count().unwrap(),4);
     integrity(&capture);
 }

 #[test]
 fn manual_cleanup_rolls_back_busy_or_unapproved_changes() {
     let t = Temp::new();
     let mut s = make(&t,MAX_COUNT,MAX_PAYLOAD);
     s.save(&text("old"),0).unwrap();
     s.save(&text("keep"),0).unwrap();
     s.set_flag(&key(&text("keep")),false,true).unwrap();
     let plan = s.preview_cleanup(14,20*DAY).unwrap();
     let blocker=Connection::open(t.path()).unwrap();
     blocker.execute_batch("BEGIN IMMEDIATE").unwrap();
     assert!(matches!(s.confirm_cleanup(&plan,20*DAY),Err(Error::Sql(5|6))));
     blocker.execute_batch("ROLLBACK").unwrap();
     s.db.execute_batch("CREATE TRIGGER extra AFTER DELETE ON history BEGIN DELETE FROM history WHERE favorite=1; END;").unwrap();
     assert!(matches!(s.confirm_cleanup(&plan,20*DAY),Err(Error::Integrity)));
     assert_eq!(s.count().unwrap(),2);
     s.db.execute_batch("DROP TRIGGER extra").unwrap();
     assert!(s.confirm_cleanup(&plan,20*DAY).unwrap().is_none());
     assert_eq!(s.count().unwrap(),1);
     assert_eq!(s.read(&key(&text("keep"))).unwrap().unwrap(),text("keep").parts);
     integrity(&s);
 }

 #[test]
 fn manual_cleanup_full_history_across_pages() {
     let t=Temp::new();
     let mut s=make(&t,MAX_COUNT,MAX_PAYLOAD);
     let tx=s.db.transaction().unwrap();
     {
         let mut insert=tx.prepare("INSERT INTO history(digest,source,captured,payload,bytes,pinned,favorite) VALUES(?1,'synthetic.exe',?2,?3,?4,?5,?6)").unwrap();
         for i in 0..1110 {
             let body=encode(&text(&format!("synthetic {i}"))).unwrap();
             insert.execute(params![&digest(&body)[..],if i<1000 {0} else {20*DAY},&body,body.len(),i<10,(5..15).contains(&i)]).unwrap();
         }
     }
     tx.commit().unwrap();
     let p=s.preview_cleanup(14,20*DAY).unwrap();
     assert_eq!((p.remove(),p.keep()),(985,125));
     assert!(s.confirm_cleanup(&p,20*DAY).unwrap().is_none());
     assert_eq!(s.count().unwrap(),125);
     assert_eq!(s.list("",0,true,false).unwrap().len(),10);
     assert_eq!(s.list("",0,false,true).unwrap().len(),10);
     integrity(&s);
 }
 #[test]fn codec_and_dedup(){
  let t=Temp::new();let mut s=make(&t,MAX_COUNT,MAX_PAYLOAD);let mut x=text("test");
  let bytes=encode(&x).unwrap();assert_eq!(&bytes[..12],&[1,0,0,0,7,b'u',b'n',b'i',b'c',b'o',b'd',b'e']);assert_eq!(decode(&bytes).unwrap(),x.parts);
  assert_eq!(digest(b"abc"),[0xba,0x78,0x16,0xbf,0x8f,0x01,0xcf,0xea,0x41,0x41,0x40,0xde,0x5d,0xae,0x22,0x23,0xb0,0x03,0x61,0xa3,0x96,0x17,0x7a,0x9c,0xb4,0x10,0xff,0x61,0xf2,0x00,0x15,0xad]);
  let k=key(&x);assert!(s.save(&x,0).unwrap());s.set_flag(&k,true,true).unwrap();s.set_flag(&k,false,true).unwrap();x.source="changed.exe".into();assert!(s.save(&x,1).unwrap());
  let rows=s.list("TEST",1,true,true).unwrap();assert_eq!(rows.len(),1);assert_eq!(rows[0].captured,1);assert_eq!(rows[0].source,x.source);assert!(rows[0].pinned&&rows[0].favorite);assert_eq!(s.read(&k).unwrap().unwrap(),x.parts);
  let mut multi=x.clone();multi.parts.push(Part::new("html",b"<b>hello</b>".to_vec()));let encoded=encode(&multi).unwrap();multi.parts.reverse();assert_eq!(encoded,encode(&multi).unwrap());
  assert!(s.save(&multi,2).unwrap());assert_eq!(s.list("hello",2,false,false).unwrap().len(),1);assert_eq!(s.list("",1,false,false).unwrap().len(),2);
  let mut bad=bytes.clone();bad.push(0);assert_eq!(decode(&bad),Err(Error::Integrity));assert!(decode(&bytes[..bytes.len()-1]).is_err());
  let large=Snapshot{source:"synthetic.exe".into(),parts:vec![Part::new("png",vec![0;MAX_ITEM])]};assert_eq!(encode(&large),Err(Error::Invalid));
  let dup=Snapshot{source:"".into(),parts:vec![x.parts[0].clone(),x.parts[0].clone()]};assert_eq!(encode(&dup),Err(Error::Invalid));
  s.clear(false).unwrap();assert_eq!(s.count().unwrap(),1);s.delete(&k).unwrap();assert_eq!(s.count().unwrap(),0);integrity(&s);
 }
 #[test]fn format_headers_are_read_only_exact_and_bounded(){
  let t=Temp::new();let mut s=make(&t,MAX_COUNT,MAX_PAYLOAD);
  let clip=Snapshot{source:"synthetic.exe".into(),parts:vec![
   Part::new("unicode",vec![65,0]),Part::new("html",b"<b>synthetic</b>".to_vec()),Part::new("rtf",br"{\rtf1 synthetic}".to_vec()),
   Part::new("png",vec![23;4*1024*1024]),Part::new("dib",vec![1;40]),Part::new("dibv5",vec![2;124]),Part::new("files",br#"["C:\\synthetic.txt"]"#.to_vec())
  ]};
  assert!(s.save(&clip,0).unwrap());let k=key(&clip);let before=std::fs::read(t.path()).unwrap();
  let ro=Store::readonly(&t.path()).unwrap().unwrap();let names=ro.format_names(&k).unwrap();
  assert_eq!(names,vec!["dib","dibv5","files","html","png","rtf","unicode"]);
  assert_eq!(std::fs::read(t.path()).unwrap(),before);drop(ro);
  assert_eq!(s.read(&k).unwrap().unwrap(),decode(&encode(&clip).unwrap()).unwrap());
  s.db.execute("UPDATE history SET payload=?1,bytes=?2",params![vec![0u8;4],4]).unwrap();
  assert_eq!(s.format_names(&k),Err(Error::Integrity));
 }
 #[test]fn count_5001(){
  let t=Temp::new();let mut s=make(&t,MAX_COUNT,MAX_PAYLOAD);
  for i in 0..5001{assert!(s.save(&text(&format!("count-{i}")),i).unwrap());}
  assert_eq!(s.count().unwrap(),5000);assert!(s.read(&key(&text("count-0"))).unwrap().is_none());
  for i in [1,5000]{assert_eq!(s.read(&key(&text(&format!("count-{i}")))).unwrap().unwrap(),text(&format!("count-{i}")).parts);}
  integrity(&s);println!("PASS 5001 real saves and oldest eviction");
 }
 #[test]fn retention_and_pinned(){
  let t=Temp::new();let mut s=make(&t,2,200);let a=text("old pinned");let b=text("boundary");let c=text("replacement");
  assert!(s.save(&a,0).unwrap());s.set_flag(&key(&a),true,true).unwrap();assert!(s.save(&b,DAY).unwrap());
  s.maintain(31*DAY).unwrap();assert_eq!(s.count().unwrap(),2);s.maintain(31*DAY+1).unwrap();assert_eq!(s.count().unwrap(),1);
  assert!(s.save(&b,32*DAY).unwrap());assert!(s.save(&c,32*DAY+1).unwrap());assert!(s.read(&key(&b)).unwrap().is_none());s.set_flag(&key(&c),true,true).unwrap();
  assert!(!s.save(&b,32*DAY+2).unwrap());assert_eq!(s.count().unwrap(),2);assert_eq!(s.read(&key(&a)).unwrap().unwrap(),a.parts);
  let t2=Temp::new();let mut p=make(&t2,10,encode(&a).unwrap().len() as i64+encode(&b).unwrap().len() as i64);
  p.save(&a,1).unwrap();p.set_flag(&key(&a),true,true).unwrap();p.save(&b,2).unwrap();p.set_flag(&key(&b),true,true).unwrap();
  assert!(!p.save(&c,3).unwrap());assert_eq!(p.count().unwrap(),2);assert!(p.read(&key(&b)).unwrap().is_some());integrity(&p);
 }
 fn preserved(s:&Store,x:&Snapshot){assert_eq!(s.count().unwrap(),1);assert_eq!(s.read(&key(x)).unwrap().unwrap(),x.parts);let rows=s.list("",0,false,false).unwrap();assert_eq!(rows[0].source,x.source);assert_eq!(rows[0].captured,0);assert!(!rows[0].pinned&&!rows[0].favorite);integrity(s);}
 #[test]fn failures_and_recovery(){
  let t=Temp::new();let mut s=make(&t,1,MAX_PAYLOAD);let x=text("must survive");s.save(&x,0).unwrap();
  let blocker=Connection::open(t.path()).unwrap();blocker.execute_batch("BEGIN IMMEDIATE").unwrap();let start=Instant::now();
  assert!(matches!(s.save(&text("locked"),1),Err(Error::Sql(5|6))));assert!(start.elapsed()<Duration::from_secs(5));blocker.execute_batch("ROLLBACK").unwrap();preserved(&s,&x);
  s.db.execute_batch("CREATE TRIGGER deny_write BEFORE INSERT ON history BEGIN SELECT RAISE(ABORT,'synthetic failure'); END;").unwrap();
  for time in [1,31*DAY]{assert_eq!(s.save(&text("denied"),time),Err(Error::Sql(19)));preserved(&s,&x);}
  s.db.execute_batch("DROP TRIGGER deny_write").unwrap();
  let pages:i64=s.db.query_row("PRAGMA page_count",[],|r|r.get(0)).unwrap();s.db.execute_batch(&format!("PRAGMA max_page_count={}",pages+2)).unwrap();
  let huge=Snapshot{source:"synthetic.exe".into(),parts:vec![Part::new("png",vec![1;1024*1024])]};
  assert_eq!(s.save(&huge,1),Err(Error::Sql(13)));preserved(&s,&x);
  s.db.execute_batch("PRAGMA max_page_count=63488").unwrap();
  let y=text("recovered");assert!(s.save(&y,1).unwrap());drop(s);let s=make(&t,1,MAX_PAYLOAD);assert_eq!(s.read(&key(&y)).unwrap().unwrap(),y.parts);integrity(&s);
 }
 #[test]fn schema_migration_and_read_only(){
  let t=Temp::new();let x=text("legacy sentinel");let payload=encode(&x).unwrap();let k=digest(&payload);
  let db=Connection::open(t.path()).unwrap();db.execute_batch("CREATE TABLE history(id INTEGER PRIMARY KEY,digest BLOB NOT NULL UNIQUE,source TEXT NOT NULL,captured INTEGER NOT NULL,payload BLOB NOT NULL,bytes INTEGER NOT NULL,pinned INTEGER NOT NULL DEFAULT 0 CHECK(pinned IN(0,1)));CREATE INDEX history_age ON history(pinned,captured,id);PRAGMA user_version=1;").unwrap();
  db.execute("INSERT INTO history(digest,source,captured,payload,bytes,pinned) VALUES(?1,?2,7,?3,?4,1)",params![&k[..],x.source,payload,payload.len()]).unwrap();drop(db);
  let s=make(&t,MAX_COUNT,MAX_PAYLOAD);let r=s.list("",1,false,true).unwrap();assert_eq!(r.len(),1);assert_eq!(r[0].summary,"legacy sentinel");assert!(!r[0].favorite);assert_eq!(r[0].captured,7);assert_eq!(s.read(&k).unwrap().unwrap(),x.parts);integrity(&s);drop(s);
  let mut read=Store::readonly(&t.path()).unwrap().unwrap();assert_eq!(read.count().unwrap(),1);assert_eq!(read.clear(true),Err(Error::Sql(8)));drop(read);
  let db=Connection::open(t.path()).unwrap();db.execute_batch("PRAGMA user_version=99").unwrap();drop(db);assert!(matches!(Store::open(&t.path(),Limits::default()),Err(Error::Schema)));
 }
 #[test]fn corrupt_migration_rolls_back(){
  let t=Temp::new();let db=Connection::open(t.path()).unwrap();db.execute_batch("CREATE TABLE history(id INTEGER PRIMARY KEY,digest BLOB NOT NULL UNIQUE,source TEXT NOT NULL,captured INTEGER NOT NULL,payload BLOB NOT NULL,bytes INTEGER NOT NULL,pinned INTEGER NOT NULL DEFAULT 0);PRAGMA user_version=1;").unwrap();
  db.execute("INSERT INTO history VALUES(1,zeroblob(32),'synthetic.exe',0,X'0102',2,0)",[]).unwrap();drop(db);
  assert!(matches!(Store::open(&t.path(),Limits::default()),Err(Error::Integrity)));
  let db=Connection::open(t.path()).unwrap();assert_eq!(db.query_row("PRAGMA user_version",[],|r|r.get::<_,i64>(0)).unwrap(),1);assert_eq!(db.query_row("SELECT COUNT(*) FROM pragma_table_info('history')",[],|r|r.get::<_,i64>(0)).unwrap(),7);
 }
 #[test]fn bulk_fixture_is_atomic(){
  let t=Temp::new();let mut s=make(&t,3,MAX_PAYLOAD);let keep=text("pinned");let old=text("old");
  s.save(&keep,0).unwrap();s.set_flag(&key(&keep),true,true).unwrap();s.save(&old,0).unwrap();
  let a=text("new-a");let b=text("new-b");
  assert_eq!(s.seed_text_transaction(vec![a.clone(),a.clone()],1),Err(Error::Sql(19)));
  assert_eq!(s.count().unwrap(),2);assert!(s.read(&key(&old)).unwrap().is_some());
  assert_eq!(s.seed_text_transaction(vec![a.clone(),b.clone(),text("overflow")],1),Err(Error::Invalid));
  assert_eq!(s.count().unwrap(),2);assert!(s.read(&key(&old)).unwrap().is_some());
  s.seed_text_transaction(vec![a.clone(),b.clone()],1).unwrap();
  assert_eq!(s.count().unwrap(),3);assert!(s.read(&key(&old)).unwrap().is_none());
  for x in [keep,a,b]{assert_eq!(s.read(&key(&x)).unwrap().unwrap(),x.parts);}
  integrity(&s);
 }
 #[test]fn real_quota(){
  let t=Temp::new();let mut s=make(&t,MAX_COUNT,MAX_PAYLOAD);
  use std::sync::{Arc,atomic::{AtomicBool,AtomicU64}};
  let done=Arc::new(AtomicBool::new(false));let peak=Arc::new(AtomicU64::new(0));let d=done.clone();let p=peak.clone();let folder=t.0.clone();
  let sampler=std::thread::spawn(move||{while !d.load(Ordering::Relaxed){if let Ok(files)=std::fs::read_dir(&folder){let size=files.filter_map(|f|f.ok()?.metadata().ok()).map(|m|m.len()).sum();p.fetch_max(size,Ordering::Relaxed);}std::thread::sleep(Duration::from_millis(2));}});
  let workload=(||->Result<()>{for i in 0..242u32{let mut blob=vec![0;1024*1024];blob[..4].copy_from_slice(&i.to_le_bytes());let x=Snapshot{source:"synthetic.exe".into(),parts:vec![Part::new("png",blob)]};if !s.save(&x,i as i64)?{return Err(Error::Invalid);}}Ok(())})();
  done.store(true,Ordering::Relaxed);sampler.join().unwrap();workload.unwrap();
  let sample=Snapshot{source:"synthetic.exe".into(),parts:vec![Part::new("png",vec![0;1024*1024])]};
  let expected=MAX_PAYLOAD/(encode(&sample).unwrap().len() as i64);
  assert_eq!(s.count().unwrap(),expected);let bytes:i64=s.db.query_row("SELECT SUM(bytes) FROM history",[],|r|r.get(0)).unwrap();assert!(bytes<=MAX_PAYLOAD);
  let pages:i64=s.db.query_row("PRAGMA max_page_count",[],|r|r.get(0)).unwrap();assert_eq!(pages,MAX_PAGES);
  let file=std::fs::metadata(t.path()).unwrap().len();let sampled=peak.load(Ordering::Relaxed);assert!(file<=248*1024*1024&&sampled>0&&sampled<=512*1024*1024);
  println!("METRIC quota bytes={bytes} db={file} sampled_peak={sampled}");
  s.db.execute_batch("UPDATE history SET pinned=1").unwrap();let before=s.list("",0,false,true).unwrap();let big=Snapshot{source:"synthetic.exe".into(),parts:vec![Part::new("png",vec![9;2*1024*1024])]};
  assert!(!s.save(&big,243).unwrap());let after=s.list("",0,false,true).unwrap();assert_eq!(before.iter().map(|r|r.key).collect::<Vec<_>>(),after.iter().map(|r|r.key).collect::<Vec<_>>());for row in after{assert!(s.read(&row.key).unwrap().is_some());}integrity(&s);
 }
}
