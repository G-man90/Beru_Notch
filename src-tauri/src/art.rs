use windows::{
    core::Result,
    Win32::{
        Graphics::Imaging::*,
        System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER},
    },
};

pub struct Art {
    pub width: u32,
    pub height: u32,
    pub bgra: Vec<u8>,
    pub dominant: [f32; 3],
}

impl Art {
    pub fn decode(encoded: &[u8]) -> Result<Self> {
        unsafe {
            let wic: IWICImagingFactory =
                CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            let stream = wic.CreateStream()?;
            stream.InitializeFromMemory(encoded)?;
            let decoder = wic.CreateDecoderFromStream(
                &stream,
                std::ptr::null(),
                WICDecodeMetadataCacheOnDemand,
            )?;
            let frame = decoder.GetFrame(0)?;
            let (mut width, mut height) = (0, 0);
            frame.GetSize(&mut width, &mut height)?;
            let ratio = (256.0 / width.max(height).max(1) as f64).min(1.0);
            width = (width as f64 * ratio).round().max(1.0) as u32;
            height = (height as f64 * ratio).round().max(1.0) as u32;
            let scaler = wic.CreateBitmapScaler()?;
            scaler.Initialize(&frame, width, height, WICBitmapInterpolationModeFant)?;
            let converter = wic.CreateFormatConverter()?;
            converter.Initialize(
                &scaler,
                &GUID_WICPixelFormat32bppPBGRA,
                WICBitmapDitherTypeNone,
                None,
                0.0,
                WICBitmapPaletteTypeCustom,
            )?;
            let mut bgra = vec![0; (width * height * 4) as usize];
            converter.CopyPixels(std::ptr::null(), width * 4, &mut bgra)?;
            let dominant = dominant(&bgra);
            Ok(Self {
                width,
                height,
                bgra,
                dominant,
            })
        }
    }

    pub fn data_uri(&self) -> String {
        data_uri("image/bmp", &self.bitmap())
    }

    pub fn bitmap(&self) -> Vec<u8> {
        let mut bitmap = Vec::with_capacity(self.bgra.len() + 54);
        bitmap.extend_from_slice(b"BM");
        bitmap.extend_from_slice(&((self.bgra.len() + 54) as u32).to_le_bytes());
        bitmap.extend_from_slice(&[0; 4]);
        bitmap.extend_from_slice(&54u32.to_le_bytes());
        bitmap.extend_from_slice(&40u32.to_le_bytes());
        bitmap.extend_from_slice(&(self.width as i32).to_le_bytes());
        bitmap.extend_from_slice(&(-(self.height as i32)).to_le_bytes());
        bitmap.extend_from_slice(&1u16.to_le_bytes());
        bitmap.extend_from_slice(&32u16.to_le_bytes());
        bitmap.extend_from_slice(&[0; 24]);
        bitmap.extend_from_slice(&self.bgra);
        bitmap
    }
}

pub fn data_uri(mime: &str, bytes: &[u8]) -> String {
    const BASE64: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut result = format!("data:{mime};base64,");
    result.reserve(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let a = chunk[0];
        let b = chunk.get(1).copied().unwrap_or(0);
        let c = chunk.get(2).copied().unwrap_or(0);
        result.push(BASE64[(a >> 2) as usize] as char);
        result.push(BASE64[((a & 3) << 4 | b >> 4) as usize] as char);
        result.push(if chunk.len() >= 2 {
            BASE64[((b & 15) << 2 | c >> 6) as usize] as char
        } else {
            '='
        });
        result.push(if chunk.len() == 3 {
            BASE64[(c & 63) as usize] as char
        } else {
            '='
        });
    }
    result
}

fn dominant(pixels: &[u8]) -> [f32; 3] {
    let mut buckets = [([0.0; 3], 0.0); 64];
    for pixel in pixels.chunks_exact(4).step_by(3) {
        let [blue, green, red, alpha] = [pixel[0], pixel[1], pixel[2], pixel[3]];
        if alpha < 100 {
            continue;
        }
        let high = red.max(green).max(blue) as f32;
        let low = red.min(green).min(blue) as f32;
        let weight = 0.05 + (high - low) / 255.0 * (high / 255.0);
        let key = (red >> 6) as usize * 16 + (green >> 6) as usize * 4 + (blue >> 6) as usize;
        let (color, total) = &mut buckets[key];
        for (sum, value) in color.iter_mut().zip([red, green, blue]) {
            *sum += weight * value as f32 / 255.0;
        }
        *total += weight;
    }
    let (color, weight) = buckets
        .into_iter()
        .max_by(|left, right| left.1.total_cmp(&right.1))
        .unwrap();
    if weight == 0.0 {
        [1.0, 0.58, 0.41]
    } else {
        color.map(|value| value / weight)
    }
}
