use anyhow::Result;
use qrcode::{QrCode, render::unicode::Dense1x2};

/// Text of a Wi-Fi QR code that phone cameras can read.
pub fn wifi(ssid: &str, passphrase: &str) -> String {
    format!("WIFI:T:WPA;S:{};P:{};;", escape(ssid), escape(passphrase))
}

/// Text of the QR code for "Pair device with QR code" in Android.
pub fn adb_pairing(name: &str, password: &str) -> String {
    format!("WIFI:T:ADB;S:{name};P:{password};;")
}

pub fn render(text: &str) -> Result<String> {
    // Swap the colors, because most terminals have a dark background.
    let code = QrCode::new(text).map_err(|e| anyhow::anyhow!("Cannot make the QR code: {e}"))?;
    Ok(code
        .render::<Dense1x2>()
        .dark_color(Dense1x2::Light)
        .light_color(Dense1x2::Dark)
        .build())
}

fn escape(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        if matches!(c, '\\' | ';' | ',' | ':' | '"') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn escapes_special_characters() {
        assert_eq!(super::wifi("a;b", "c:d"), "WIFI:T:WPA;S:a\\;b;P:c\\:d;;");
    }
}
