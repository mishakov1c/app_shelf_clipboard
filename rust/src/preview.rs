//! Bounded, non-executing image previews. Unsupported compression is rejected.
use std::io::Cursor;
pub const W:usize=128;pub const H:usize=96;
const MAX_PIXELS:usize=16*1024*1024;
const MAX_DECODE:usize=64*1024*1024;
fn u16_at(b:&[u8],i:usize)->Option<u16>{Some(u16::from_le_bytes(b.get(i..i+2)?.try_into().ok()?))}
fn u32_at(b:&[u8],i:usize)->Option<u32>{Some(u32::from_le_bytes(b.get(i..i+4)?.try_into().ok()?))}
fn dimensions(w:usize,h:usize)->Option<()>{
 if w==0||h==0||w>16384||h>16384||w.checked_mul(h)?>MAX_PIXELS{return None;}Some(())
}
fn thumbnail(w:usize,h:usize,mut pixel:impl FnMut(usize,usize)->[u8;4])->Vec<u8>{
 let (dw,dh)=if w*H>h*W{(W,(h*W/w).max(1))}else{((w*H/h).max(1),H)};
 let mut out=vec![0;W*H*4];let left=(W-dw)/2;let top=(H-dh)/2;
 for y in 0..dh{for x in 0..dw{let d=((y+top)*W+x+left)*4;out[d..d+4].copy_from_slice(&pixel(x*w/dw,y*h/dh));}}out
}
pub fn png_extent(b:&[u8])->Option<usize>{
 if b.get(..8)?!=b"\x89PNG\r\n\x1a\n"{return None;}
 let mut p=8usize;let mut first=true;
 loop{
  let head=b.get(p..p.checked_add(8)?)?;let n=u32::from_be_bytes(head[..4].try_into().ok()?) as usize;
  if first&&(n!=13||&head[4..]!=b"IHDR"){return None;}first=false;
  let end=p.checked_add(12)?.checked_add(n)?;b.get(p..end)?;
  if &head[4..]==b"IEND"{return (n==0).then_some(end);}
  p=end;
 }
}
fn png_pixels(b:&[u8])->Option<(usize,usize,usize,Vec<u8>)>{
 let extent=png_extent(b)?;let mut decoder=png::Decoder::new(Cursor::new(&b[..extent]));
 decoder.set_transformations(png::Transformations::EXPAND|png::Transformations::STRIP_16);
 decoder.set_limits(png::Limits{bytes:MAX_DECODE});
 let mut reader=decoder.read_info().ok()?;let info=reader.info();let (w,h)=(info.width as usize,info.height as usize);dimensions(w,h)?;
 let size=reader.output_buffer_size();if size>MAX_DECODE{return None;}
 let mut data=vec![0;size];let info=reader.next_frame(&mut data).ok()?;
 use png::ColorType::*;
 let channels=match info.color_type{Grayscale=>1,GrayscaleAlpha=>2,Rgb=>3,Rgba=>4,Indexed=>return None};
 if info.bit_depth!=png::BitDepth::Eight||info.buffer_size()!=w.checked_mul(h)?.checked_mul(channels)?{return None;}
 Some((w,h,channels,data))
}
fn pixel(data:&[u8],channels:usize,p:usize)->[u8;4]{match channels{1=>[data[p],data[p],data[p],255],2=>[data[p],data[p],data[p],data[p+1]],3=>[data[p],data[p+1],data[p+2],255],_=>[data[p],data[p+1],data[p+2],data[p+3]]}}
/// Reuse an already validated, native-size preview for the selected PNG.
pub fn rgba_thumb(width:u32,height:u32,rgba:&[u8])->Option<Vec<u8>>{
 let (w,h)=(width as usize,height as usize);
 dimensions(w,h)?;
 if w.checked_mul(h)?.checked_mul(4)?!=rgba.len(){return None;}
 Some(thumbnail(w,h,|x,y|pixel(rgba,4,(y*w+x)*4)))
}
pub fn png_thumb(b:&[u8])->Option<Vec<u8>>{
 let (w,h,channels,data)=png_pixels(b)?;
 Some(thumbnail(w,h,|x,y|pixel(&data,channels,(y*w+x)*channels)))
}
/// Decode exactly one selected image at native resolution, with the same
/// dimensional/decode bounds as thumbnails. Never cache these in list rows.
pub fn png_rgba(b:&[u8])->Option<(u32,u32,Vec<u8>)>{
 let (w,h,channels,data)=png_pixels(b)?;
 if channels==4{return Some((w as u32,h as u32,data));}
 let mut out=Vec::with_capacity(w.checked_mul(h)?.checked_mul(4)?);
 for p in (0..w*h*channels).step_by(channels){out.extend_from_slice(&pixel(&data,channels,p));}
 Some((w as u32,h as u32,out))
}
/// Native-resolution, straight-alpha BGRA DIBV5 for Windows clipboard consumers.
/// The original PNG remains authoritative (including its original metadata/bit depth).
/// This transient interoperability representation is never written to history.
pub fn png_dibv5(b:&[u8])->Option<Vec<u8>>{
 let (w,h,rgba)=png_rgba(b)?;
 let size=rgba.len();let mut out=vec![0;124usize.checked_add(size)?];
 for (offset,value) in [(0,124),(4,w),(8,h),(16,3),(20,u32::try_from(size).ok()?),
  (40,0x00ff0000),(44,0x0000ff00),(48,0x000000ff),(52,0xff000000),(56,0x73524742),(108,4)]{
  out[offset..offset+4].copy_from_slice(&value.to_le_bytes());
 }
 out[12..14].copy_from_slice(&1u16.to_le_bytes());out[14..16].copy_from_slice(&32u16.to_le_bytes());
 // Positive DIB height means bottom-up. Do not premultiply or discard transparent RGB.
 let stride=w as usize*4;
 for y in 0..h as usize{for x in 0..w as usize{
  let src=y*stride+x*4;let dst=124+(h as usize-1-y)*stride+x*4;
  out[dst..dst+4].copy_from_slice(&[rgba[src+2],rgba[src+1],rgba[src],rgba[src+3]]);
 }}
 Some(out)
}
struct Dib{w:usize,h:usize,top_down:bool,stride:usize,offset:usize,bpp:usize,alpha:bool}
impl Dib{
 fn parse(b:&[u8])->Option<Self>{
  let header=u32_at(b,0)? as usize;if !matches!(header,40|52|56|108|124)||header>b.len(){return None;}
  let width=u32_at(b,4)? as i32;let height=u32_at(b,8)? as i32;
  let w=usize::try_from(width).ok()?;let h=height.checked_abs()? as usize;dimensions(w,h)?;
  if u16_at(b,12)?!=1||u32_at(b,32)?!=0{return None;}
  let bits=u16_at(b,14)?;let compression=u32_at(b,16)?;
  let (bpp,offset,alpha)=match (bits,compression){
   (24,0)=>(3,header,false),
   (32,0)=>(4,header,false),
   (32,3|6)=>{
    if u32_at(b,40)?!=0x00ff0000||u32_at(b,44)?!=0x0000ff00||u32_at(b,48)?!=0x000000ff{return None;}
    let a=if header>=56||compression==6{u32_at(b,52)?}else{0};
    if a!=0&&a!=0xff000000{return None;}
    (4,if header==40{if compression==6{56}else{52}}else{header},a!=0)
   },_=>return None
  };
  // Embedded/linked ICC profiles need independent offset validation; not supported here.
  if header==124&&(u32_at(b,112)?!=0||u32_at(b,116)?!=0){return None;}
  let stride=w.checked_mul(bpp)?.checked_add(3)?&!3;
  b.get(offset..offset.checked_add(stride.checked_mul(h)?)?)?;
  Some(Self{w,h,top_down:height<0,stride,offset,bpp,alpha})
 }
 fn end(&self)->usize{self.offset+self.stride*self.h}
}
pub fn dib_extent(b:&[u8])->Option<usize>{Some(Dib::parse(b)?.end())}
pub fn dib_thumb(b:&[u8])->Option<Vec<u8>>{
 let d=Dib::parse(b)?;
 Some(thumbnail(d.w,d.h,|x,y|{let y=if d.top_down{y}else{d.h-1-y};let p=d.offset+y*d.stride+x*d.bpp;[b[p+2],b[p+1],b[p],if d.alpha{b[p+3]}else{255}]}))
}
pub fn dib_rgba(b:&[u8])->Option<(u32,u32,Vec<u8>)>{
 let d=Dib::parse(b)?;let mut rgba=Vec::with_capacity(d.w.checked_mul(d.h)?.checked_mul(4)?);
 for y in 0..d.h{let src_y=if d.top_down{y}else{d.h-1-y};for x in 0..d.w{let p=d.offset+src_y*d.stride+x*d.bpp;rgba.extend_from_slice(&[b[p+2],b[p+1],b[p],if d.alpha{b[p+3]}else{255}]);}}
 Some((d.w as u32,d.h as u32,rgba))
}
pub fn dib_png(b:&[u8])->Option<Vec<u8>>{
 let (w,h,rgba)=dib_rgba(b)?;
 let mut out=Vec::new();{
  let mut encoder=png::Encoder::new(&mut out,w,h);encoder.set_color(png::ColorType::Rgba);encoder.set_depth(png::BitDepth::Eight);
  let mut writer=encoder.write_header().ok()?;writer.write_image_data(&rgba).ok()?;writer.finish().ok()?;
 }Some(out)
}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn dib_bounds_and_orientation(){
  let mut b=vec![0;56];b[..4].copy_from_slice(&40u32.to_le_bytes());b[4..8].copy_from_slice(&2u32.to_le_bytes());b[8..12].copy_from_slice(&(-2i32).to_le_bytes());b[12..14].copy_from_slice(&1u16.to_le_bytes());b[14..16].copy_from_slice(&24u16.to_le_bytes());
  b[40..56].copy_from_slice(&[0,0,255,0,255,0,0,0,255,0,0,255,255,255,0,0]);
  let thumb=dib_thumb(&b).unwrap();assert_eq!(thumb.len(),W*H*4);assert_eq!(&thumb[16*4..17*4],&[255,0,0,255]);assert_eq!(dib_extent(&b),Some(56));let png=dib_png(&b).unwrap();assert_eq!(&png[16..24],&[0,0,0,2,0,0,0,2]);assert_eq!(png_thumb(&png),Some(thumb));assert_eq!(png_rgba(&png),dib_rgba(&b));assert_eq!(dib_rgba(&b).unwrap().2.len(),16);assert!(dib_thumb(&b[..55]).is_none());
  b[4..8].copy_from_slice(&u32::MAX.to_le_bytes());assert!(dib_thumb(&b).is_none());
 }
 #[test]fn selected_preview_preserves_native_pixels(){
  let (w,h)=(640u32,360u32);let mut rgba=vec![0u8;w as usize*h as usize*4];
  for (i,px) in rgba.chunks_exact_mut(4).enumerate(){px.copy_from_slice(&[(i%251) as u8,90,170,255]);}
  let mut encoded=Vec::new();{
   let mut encoder=png::Encoder::new(&mut encoded,w,h);encoder.set_color(png::ColorType::Rgba);encoder.set_depth(png::BitDepth::Eight);
   let mut writer=encoder.write_header().unwrap();writer.write_image_data(&rgba).unwrap();writer.finish().unwrap();
  }
  assert_eq!(png_rgba(&encoded),Some((w,h,rgba)));assert_eq!(png_thumb(&encoded).unwrap().len(),W*H*4);
  assert!(png_rgba(b"invalid").is_none());
 }
 #[test]fn png_rejects_bad_header(){assert!(png_thumb(b"not png").is_none());assert!(png_extent(b"\x89PNG\r\n\x1a\n").is_none());}
}
