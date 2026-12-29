//! Reads the QR codes in a captured PNG, on the Mac, with the Vision framework.

use crate::error::CaptureResult;

#[derive(Debug, Clone, PartialEq)]
pub struct QrCode {
    pub text: String,
    /// Part of the image it covers, from 0 to 1.
    pub share: f64,
}

/// The QR codes with text in them, from the largest to the smallest, each content once.
pub fn read_qr_codes(png: &[u8]) -> CaptureResult<Vec<QrCode>> {
    Ok(largest_first(platform::read(png)?))
}

fn largest_first(mut codes: Vec<QrCode>) -> Vec<QrCode> {
    codes.sort_by(|a, b| b.share.total_cmp(&a.share));
    let mut kept: Vec<QrCode> = Vec::new();
    for code in codes {
        if !code.text.is_empty() && !kept.iter().any(|other| other.text == code.text) {
            kept.push(code);
        }
    }
    kept
}

#[cfg(target_os = "macos")]
mod platform {
    use objc2::rc::{autoreleasepool, Retained};
    use objc2::AnyThread;
    use objc2_foundation::{NSArray, NSData, NSDictionary};
    use objc2_vision::{
        VNBarcodeSymbologyQR, VNDetectBarcodesRequest, VNImageRequestHandler, VNRequest,
    };

    use super::QrCode;
    use crate::error::{CaptureError, CaptureResult};

    pub fn read(png: &[u8]) -> CaptureResult<Vec<QrCode>> {
        autoreleasepool(|_| {
            let handler = VNImageRequestHandler::initWithData_options(
                VNImageRequestHandler::alloc(),
                &NSData::with_bytes(png),
                &NSDictionary::new(),
            );
            let request = unsafe { VNDetectBarcodesRequest::new() };
            // Only QR: lines of text can pass for other kinds of barcode.
            if let Some(qr) = unsafe { VNBarcodeSymbologyQR } {
                unsafe { request.setSymbologies(&NSArray::from_slice(&[qr])) };
            }
            let as_request: Retained<VNRequest> = request.clone().into_super().into_super();
            handler
                .performRequests_error(&NSArray::from_retained_slice(&[as_request]))
                .map_err(|error| CaptureError::CaptureFailed(error.to_string()))?;

            let Some(found) = (unsafe { request.results() }) else {
                return Ok(Vec::new());
            };
            Ok(found
                .iter()
                .filter_map(|code| {
                    let text = unsafe { code.payloadStringValue() }?.to_string();
                    let size = unsafe { code.boundingBox() }.size;
                    Some(QrCode {
                        text,
                        share: size.width * size.height,
                    })
                })
                .collect())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn code(text: &str, share: f64) -> QrCode {
        QrCode {
            text: text.into(),
            share,
        }
    }

    #[test]
    fn the_largest_code_goes_first_and_repeated_or_empty_ones_go_away() {
        let codes = vec![code("a", 0.1), code("", 0.9), code("b", 0.3), code("a", 0.2)];
        assert_eq!(largest_first(codes), vec![code("b", 0.3), code("a", 0.2)]);
    }
}

/// Reading real codes, drawn here.
#[cfg(all(test, target_os = "macos"))]
mod reading_tests {
    use image::{ImageFormat, Rgba, RgbaImage};

    use super::*;

    /// White, with each code at a point and four pixels per module.
    fn draw(width: u32, height: u32, codes: &[(&str, u32, u32)]) -> Vec<u8> {
        const MODULE: u32 = 4;
        let mut picture = RgbaImage::from_pixel(width, height, Rgba([255; 4]));
        for (text, left, top) in codes {
            let code = qrcode::QrCode::new(text).unwrap();
            let side = code.width() as u32;
            for (index, color) in code.to_colors().into_iter().enumerate() {
                if color == qrcode::Color::Light {
                    continue;
                }
                let (x, y) = (index as u32 % side * MODULE, index as u32 / side * MODULE);
                for dx in 0..MODULE {
                    for dy in 0..MODULE {
                        picture.put_pixel(left + x + dx, top + y + dy, Rgba([0, 0, 0, 255]));
                    }
                }
            }
        }
        let mut png = std::io::Cursor::new(Vec::new());
        picture.write_to(&mut png, ImageFormat::Png).unwrap();
        png.into_inner()
    }

    #[test]
    fn reads_a_code_and_how_much_it_covers() {
        let address = "https://example.com/menú?mesa=7&idioma=es";
        let codes = read_qr_codes(&draw(200, 200, &[(address, 30, 30)])).unwrap();
        assert_eq!(codes.len(), 1);
        assert_eq!(codes[0].text, address);
        assert!((0.3..0.7).contains(&codes[0].share), "{codes:?}");
    }

    #[test]
    fn reads_two_codes() {
        let png = draw(700, 300, &[("first", 40, 40), ("second", 440, 40)]);
        let mut found: Vec<String> =
            read_qr_codes(&png).unwrap().into_iter().map(|code| code.text).collect();
        found.sort();
        assert_eq!(found, ["first", "second"]);
    }

    #[test]
    fn a_picture_without_codes_has_none() {
        assert!(read_qr_codes(&draw(300, 200, &[])).unwrap().is_empty());
    }
}
