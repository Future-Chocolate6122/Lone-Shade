//! This PC's screens and sound outputs, for the lists that choose one.

/// A screen the game can show on: its Windows name, its own, and its modes (width, height, Hz).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Screen {
    pub device: String,
    pub name: String,
    pub primary: bool,
    pub modes: Vec<(u32, u32, u32)>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Devices {
    pub screens: Vec<Screen>,
    /// The active sound outputs' ids and names, by name (the game lists the same,
    /// `audio::output_devices`).
    pub sound: Vec<(String, String)>,
}

pub fn read() -> Devices {
    let screens = dsconfig::display::monitors()
        .into_iter()
        .map(|m| Screen { modes: dsconfig::display::modes(&m.device).into_iter().map(|x| (x.w, x.h, x.hz)).collect(), device: m.device, name: m.name, primary: m.primary })
        .collect();
    // SAFETY: called from a thread of its own, which makes and leaves its COM.
    let mut sound = unsafe { sound() }.unwrap_or_default();
    sound.sort_by(|a, b| a.1.cmp(&b.1));
    Devices { screens, sound }
}

unsafe fn sound() -> windows::core::Result<Vec<(String, String)>> {
    use windows::Win32::Foundation::PROPERTYKEY;
    use windows::Win32::Media::Audio::{DEVICE_STATE_ACTIVE, IMMDeviceEnumerator, MMDeviceEnumerator, eRender};
    use windows::Win32::System::Com::StructuredStorage::PropVariantClear;
    use windows::Win32::System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree, STGM_READ};
    use windows::Win32::System::Variant::VT_LPWSTR;
    // PKEY_Device_FriendlyName.
    const FRIENDLY_NAME: PROPERTYKEY = PROPERTYKEY { fmtid: windows::core::GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0), pid: 14 };
    // SAFETY: each pointer comes from the call before it and is freed once read.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let list = all.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
        let mut out = Vec::new();
        for i in 0..list.GetCount()? {
            let Ok(d) = list.Item(i) else { continue };
            let Ok(raw) = d.GetId() else { continue };
            let id = raw.to_string().unwrap_or_default();
            CoTaskMemFree(Some(raw.0 as *const _));
            let mut name = String::new();
            if let Ok(mut pv) = d.OpenPropertyStore(STGM_READ).and_then(|s| s.GetValue(&FRIENDLY_NAME)) {
                if pv.Anonymous.Anonymous.vt == VT_LPWSTR {
                    name = pv.Anonymous.Anonymous.Anonymous.pwszVal.to_string().unwrap_or_default();
                }
                let _ = PropVariantClear(&mut pv);
            }
            if !id.is_empty() && !name.is_empty() {
                out.push((id, name));
            }
        }
        Ok(out)
    }
}
