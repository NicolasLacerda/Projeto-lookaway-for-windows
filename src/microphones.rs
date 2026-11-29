use super::*;
use windows::core::{Interface, PWSTR};
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::StructuredStorage::{PropVariantClear, PropVariantToStringAlloc};
use windows::Win32::System::Com::*;

struct Apartment(bool);
impl Drop for Apartment {
    fn drop(&mut self) {
        if self.0 {
            unsafe {
                CoUninitialize();
            }
        }
    }
}

fn with_devices<T>(
    read: impl FnOnce(&IMMDeviceCollection) -> windows::core::Result<T>,
) -> windows::core::Result<T> {
    unsafe {
        let init = CoInitializeEx(None, COINIT_MULTITHREADED);
        if init.is_err() && init.0 as u32 != 0x80010106 {
            init.ok()?;
        }
        let _apartment = Apartment(init.is_ok());
        let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let devices = e.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE)?;
        read(&devices)
    }
}

unsafe fn take_string(ptr: PWSTR) -> String {
    let s = unsafe { ptr.to_string() }.unwrap_or_default();
    unsafe { CoTaskMemFree(Some(ptr.0.cast())) };
    s
}

#[tauri::command]
pub fn input_devices() -> Result<Vec<Value>, String> {
    with_devices(|devices| unsafe {
        let mut entries = Vec::new();
        for i in 0..devices.GetCount()? {
            let d = devices.Item(i)?;
            let id = take_string(d.GetId()?);
            let name = d
                .OpenPropertyStore(STGM_READ)
                .and_then(|store| {
                    let mut value = store.GetValue(&PKEY_Device_FriendlyName)?;
                    let result = PropVariantToStringAlloc(&value).map(|name| take_string(name));
                    let _ = PropVariantClear(&mut value);
                    result
                })
                .unwrap_or_else(|_| id.clone());
            entries.push(json!({"id":id,"name":name}));
        }
        Ok(entries)
    })
    .map_err(|_| "Windows could not list the connected microphones.".into())
}

pub fn any_active(ignored: &[String], excluded_apps: &[String]) -> bool {
    with_devices(|devices| unsafe {
        for i in 0..devices.GetCount()? {
            let Ok(device) = devices.Item(i) else {
                continue;
            };
            let Ok(raw) = device.GetId() else { continue };
            if ignored.contains(&take_string(raw)) {
                continue;
            }
            let Ok(manager) = device.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) else {
                continue;
            };
            let Ok(sessions) = manager.GetSessionEnumerator() else {
                continue;
            };
            for j in 0..sessions.GetCount().unwrap_or(0) {
                let Ok(session) = sessions.GetSession(j) else {
                    continue;
                };
                if session.GetState().ok() != Some(AudioSessionStateActive) {
                    continue;
                }
                let exe = session
                    .cast::<IAudioSessionControl2>()
                    .and_then(|s| s.GetProcessId())
                    .ok()
                    .and_then(process_image_name);
                if !exe.is_some_and(|name| automation::is_excluded(&name, excluded_apps)) {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    })
    .unwrap_or(false)
}
