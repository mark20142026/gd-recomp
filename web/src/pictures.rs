//! Pictures: the few CoreGraphics calls the game reads its PNG files with. A picture is only unpacked where the game wants it.
use crate::*;
struct Pic { data: Vec<u8>, w: usize, h: usize, alpha: bool }
struct Ctx { at: u64, w: usize, h: usize, row: usize }
fn head(d: Vec<u8>) -> Option<Pic> { let mut k = png::Decoder::new(std::io::Cursor::new(&d)); k.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16); let r = k.read_info().ok()?; let (i, c) = (r.info().size(), r.output_color_type().0); let _ = r; Some(Pic { w: i.0 as usize, h: i.1 as usize, alpha: matches!(c, png::ColorType::Rgba | png::ColorType::GrayscaleAlpha), data: d }) }
fn draw(p: &Pic, c: &Ctx) -> Option<()> {
    let mut k = png::Decoder::new(std::io::Cursor::new(&p.data)); k.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16); k.ignore_checksums(true); let mut r = k.read_info().ok()?; let n = r.output_color_type().0.samples();
    let mut y = 0; let mut put = |row: &[u8], y: usize| { if y >= c.h { return } let o = unsafe { std::slice::from_raw_parts_mut((c.at as usize + y * c.row) as *mut [u8; 4], c.w.min(p.w)) };
        match n { 4 => for (d, s) in o.iter_mut().zip(row.chunks_exact(4)) { let a = s[3] as u32; *d = if a == 255 { [s[0], s[1], s[2], 255] } else if a == 0 { [0; 4] } else { let m = |v: u8| { let t = v as u32 * a + 128; ((t + (t >> 8)) >> 8) as u8 }; [m(s[0]), m(s[1]), m(s[2]), s[3]] } }, 3 => for (d, s) in o.iter_mut().zip(row.chunks_exact(3)) { *d = [s[0], s[1], s[2], 255] },
            2 => for (d, s) in o.iter_mut().zip(row.chunks_exact(2)) { let v = ((s[0] as u32 * s[1] as u32 + 127) / 255) as u8; *d = [v, v, v, s[1]] }, _ => for (d, s) in o.iter_mut().zip(row) { *d = [*s, *s, *s, 255] } } };
    if r.info().interlaced { let mut b = vec![0; r.output_buffer_size()?]; let f = r.next_frame(&mut b).ok()?; for (y, l) in b.chunks_exact(f.line_size).enumerate() { put(l, y) } } else { while let Some(l) = r.next_row().ok()? { put(l.data(), y); y += 1 } } Some(())
}
unsafe fn pic(a: u64) -> &'static Pic { &*(a as usize as *const Pic) }
// picture and source are the same object: given back once, by the picture
system! { find;
    "_CGImageSourceCreateWithData" => |c| { let d = objc::data_of(c.x(0)); c.ret(match head(d) { Some(p) => Box::into_raw(Box::new(p)) as usize as u64, None => { log!("a picture that is no PNG"); 0 } }) };
    "_CGImageSourceCreateImageAtIndex" => |c| {}; "_CGImageGetWidth" => |c| c.ret(pic(c.x(0)).w as u64); "_CGImageGetHeight" => |c| c.ret(pic(c.x(0)).h as u64); "_CGImageGetAlphaInfo" => |c| c.ret(if pic(c.x(0)).alpha { 3 } else { 5 }); "_CGImageGetBitsPerComponent" => |c| c.ret(8); "_CGImageGetColorSpace" | "_CGColorSpaceCreateDeviceRGB" => |c| c.ret(1); "_CGColorSpaceRelease" | "_CGContextClearRect" | "_CGContextTranslateCTM" => |c| {};
    "_CGBitmapContextCreate" => |c| c.ret(Box::into_raw(Box::new(Ctx { at: c.x(0), w: c.n(1), h: c.n(2), row: c.n(4) })) as usize as u64); "_CGContextRelease" => |c| drop(Box::from_raw(c.p::<Ctx>(0)));
    "_CGContextDrawImage" => |c| { if draw(pic(c.x(1)), &*c.p::<Ctx>(0)).is_none() { log!("a damaged picture") } drop(Box::from_raw(c.p::<Pic>(1))) };
}
