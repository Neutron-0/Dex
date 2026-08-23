//! Windows OS integration (Registry auto-start, directories)

use windows::core::PCWSTR;
use windows::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER,
    KEY_ALL_ACCESS, REG_SZ,
};

pub fn set_auto_start(enable: bool) -> Result<(), String> {
    let run_key_path: Vec<u16> = "Software\\Microsoft\\Windows\\CurrentVersion\\Run\0"
        .encode_utf16()
        .collect();
    let app_name: Vec<u16> = "Dex\0".encode_utf16().collect();

    unsafe {
        let mut hkey = HKEY::default();
        let status = RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(run_key_path.as_ptr()),
            0,
            KEY_ALL_ACCESS,
            &mut hkey,
        );

        if status.is_err() {
            return Err("Failed to open Windows Run registry key".into());
        }

        if enable {
            let exe_path = std::env::current_exe().map_err(|e| e.to_string())?;
            let exe_str = format!("\"{}\"", exe_path.display());
            let exe_utf16: Vec<u16> = exe_str.encode_utf16().chain(std::iter::once(0)).collect();

            let _ = RegSetValueExW(
                hkey,
                PCWSTR(app_name.as_ptr()),
                0,
                REG_SZ,
                Some(std::slice::from_raw_parts(
                    exe_utf16.as_ptr() as *const u8,
                    exe_utf16.len() * 2,
                )),
            );
        } else {
            let _ = RegDeleteValueW(hkey, PCWSTR(app_name.as_ptr()));
        }

        let _ = RegCloseKey(hkey);
    }
    Ok(())
}
