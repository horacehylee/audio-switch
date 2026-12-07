use serde::Serialize;
use tauri::AppHandle;
use windows::core::{GUID, IUnknown, Interface, PCWSTR, PWSTR};
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Media::Audio::{
    DEVICE_STATE, DEVICE_STATE_ACTIVE, EDataFlow, ERole, IMMDevice, IMMDeviceEnumerator,
    IMMNotificationClient, IMMNotificationClient_Impl, MMDeviceEnumerator,
};
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::Win32::System::Com::{
    CLSCTX_ALL, CoCreateInstance, CoInitializeEx, CoTaskMemFree, STGM_READ,
    COINIT_APARTMENTTHREADED,
};
use windows::Win32::System::Variant::VT_LPWSTR;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Endpoint {
    pub id: String,
    pub name: String,
    pub is_default: bool,
}

/// COM objects the app keeps alive for its whole lifetime. Every call goes
/// through the main thread that created them.
pub struct Audio {
    enumerator: IMMDeviceEnumerator,
    policy: IUnknown,
}

// Marker-only: the objects are apartment-bound. The impls satisfy Tauri's
// managed-state bounds while real access stays on the main thread.
unsafe impl Send for Audio {}
unsafe impl Sync for Audio {}

const CLSID_POLICY_CONFIG: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);

// CPolicyConfigClient's default interface (EreTIk PolicyConfig.h layout,
// stable since Windows 7). Undocumented; used by SoundSwitch/EarTrumpet.
windows_core::define_interface!(
    IPolicyConfig,
    IPolicyConfig_Vtbl,
    0xf8679f50_850a_41cf_9c72_430f290290c8
);
#[repr(C)]
pub struct IPolicyConfig_Vtbl {
    pub base: windows_core::IUnknown_Vtbl,
    pub get_mix_format: unsafe extern "system" fn(*mut core::ffi::c_void, PCWSTR, *mut *mut core::ffi::c_void) -> windows_core::HRESULT,
    pub get_device_format: unsafe extern "system" fn(*mut core::ffi::c_void, PCWSTR, i32, *mut *mut core::ffi::c_void) -> windows_core::HRESULT,
    pub reset_device_format: unsafe extern "system" fn(*mut core::ffi::c_void, PCWSTR) -> windows_core::HRESULT,
    pub set_device_format: unsafe extern "system" fn(*mut core::ffi::c_void, PCWSTR, *mut core::ffi::c_void, *mut core::ffi::c_void) -> windows_core::HRESULT,
    pub get_processing_period: unsafe extern "system" fn(*mut core::ffi::c_void, PCWSTR, *mut i64, *mut i64) -> windows_core::HRESULT,
    pub set_processing_period: unsafe extern "system" fn(*mut core::ffi::c_void, PCWSTR, *mut i64) -> windows_core::HRESULT,
    pub get_share_mode: unsafe extern "system" fn(*mut core::ffi::c_void, PCWSTR, *mut core::ffi::c_void) -> windows_core::HRESULT,
    pub set_share_mode: unsafe extern "system" fn(*mut core::ffi::c_void, PCWSTR, *mut core::ffi::c_void) -> windows_core::HRESULT,
    pub get_property_value: unsafe extern "system" fn(*mut core::ffi::c_void, PCWSTR, *const core::ffi::c_void, *mut core::ffi::c_void) -> windows_core::HRESULT,
    pub set_property_value: unsafe extern "system" fn(*mut core::ffi::c_void, PCWSTR, *const core::ffi::c_void, *mut core::ffi::c_void) -> windows_core::HRESULT,
    pub set_default_endpoint: unsafe extern "system" fn(*mut core::ffi::c_void, PCWSTR, ERole) -> windows_core::HRESULT,
    pub set_endpoint_visibility: unsafe extern "system" fn(*mut core::ffi::c_void, PCWSTR, i32) -> windows_core::HRESULT,
}

/// Initializes COM on the calling thread; ignores "already initialized with
/// a different apartment model" because both models work for our usage.
pub fn init_com() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
}

unsafe fn device_id(device: &IMMDevice) -> Result<String, windows::core::Error> {
    let id = device.GetId()?;
    let text = PWSTR(id.as_ptr()).to_string()?;
    CoTaskMemFree(Some(id.as_ptr() as _));
    Ok(text)
}

unsafe fn friendly_name(device: &IMMDevice) -> Result<String, windows::core::Error> {
    let store = device.OpenPropertyStore(STGM_READ)?;
    let pv = store.GetValue(&PKEY_Device_FriendlyName)?;
    Ok(prop_string(&pv).unwrap_or_else(|| "Unknown device".into()))
}

/// Reads VT_LPWSTR PROPVARIANTs produced by the property store.
unsafe fn prop_string(pv: &PROPVARIANT) -> Option<String> {
    // SAFETY: vt/pwszVal reads follow the documented PROPVARIANT layout.
    let inner = &pv.Anonymous.Anonymous;
    if inner.vt == VT_LPWSTR {
        let ptr = inner.Anonymous.pwszVal;
        if !ptr.0.is_null() {
            return ptr.to_string().ok();
        }
    }
    None
}

fn list(enumerator: &IMMDeviceEnumerator) -> Result<Vec<Endpoint>, windows::core::Error> {
    unsafe {
        let collection = enumerator.EnumAudioEndpoints(EDataFlow(0), DEVICE_STATE_ACTIVE)?;
        let count = collection.GetCount()?;
        let default = enumerator.GetDefaultAudioEndpoint(EDataFlow(0), ERole(0))?;
        let default_id = device_id(&default)?;
        let mut out = Vec::with_capacity(count as usize);
        for i in 0..count {
            let device = collection.Item(i)?;
            let id = device_id(&device)?;
            let name = friendly_name(&device)?;
            out.push(Endpoint { is_default: id == default_id, id, name });
        }
        Ok(out)
    }
}

/// Enumerates active render endpoints on a one-off COM-enabled thread.
pub fn list_free() -> Result<Vec<Endpoint>, windows::core::Error> {
    init_com();
    unsafe {
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        list(&enumerator)
    }
}

impl Audio {
    /// Must be called from a COM-initialized thread; keeps both objects alive.
    pub fn new() -> Result<Self, windows::core::Error> {
        unsafe {
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let policy: IUnknown = CoCreateInstance(&CLSID_POLICY_CONFIG, None, CLSCTX_ALL)?;
            Ok(Self { enumerator, policy })
        }
    }

    pub fn list(&self) -> Result<Vec<Endpoint>, windows::core::Error> {
        list(&self.enumerator)
    }

    /// Sets the default endpoint for eConsole and eMultimedia roles.
    pub fn set_default(&self, id: &str) -> Result<(), windows::core::Error> {
        let pc: IPolicyConfig = self.policy.cast::<IPolicyConfig>()?;
        let wide: Vec<u16> = id.encode_utf16().chain(std::iter::once(0)).collect();
        let id_ptr = PCWSTR(wide.as_ptr());
        unsafe {
            let vtbl = pc.vtable();
            for role in [0i32 /* eConsole */, 1 /* eMultimedia */] {
                (vtbl.set_default_endpoint)(pc.as_raw(), id_ptr, ERole(role)).ok()?;
            }
        }
        Ok(())
    }
}

/// IMMNotificationClient that hops to the main thread on default changes;
/// the callback runs on an OS-owned COM thread and must not touch our
/// apartment-bound audio objects.
#[windows_implement::implement(IMMNotificationClient)]
struct DefaultWatcher {
    app: AppHandle,
}

impl IMMNotificationClient_Impl for DefaultWatcher_Impl {
    fn OnDeviceStateChanged(
        &self,
        _device_id: &PCWSTR,
        _new_state: DEVICE_STATE,
    ) -> windows_core::Result<()> {
        Ok(())
    }

    fn OnDeviceAdded(&self, _device_id: &PCWSTR) -> windows_core::Result<()> {
        Ok(())
    }

    fn OnDeviceRemoved(&self, _device_id: &PCWSTR) -> windows_core::Result<()> {
        Ok(())
    }

    fn OnDefaultDeviceChanged(
        &self,
        flow: EDataFlow,
        role: ERole,
        _default_device_id: &PCWSTR,
    ) -> windows_core::Result<()> {
        if flow.0 == 0 && role.0 == 0 {
            let outer = self.app.clone();
            let inner = outer.clone();
            let _ = outer.run_on_main_thread(move || {
                crate::commands::emit_changed(&inner);
            });
        }
        Ok(())
    }

    fn OnPropertyValueChanged(
        &self,
        _device_id: &PCWSTR,
        _key: &windows::Win32::Foundation::PROPERTYKEY,
    ) -> windows_core::Result<()> {
        Ok(())
    }
}

/// Spawns a background thread that owns its own enumerator + notification
/// client and parks forever so the registration stays alive.
pub fn start_watcher(app: AppHandle) -> Result<(), windows::core::Error> {
    std::thread::spawn(move || {
        init_com();
        let watcher = DefaultWatcher { app };
        let client: IMMNotificationClient = watcher.into();
        let enumerator: Result<IMMDeviceEnumerator, windows::core::Error> = unsafe {
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
        };
        match enumerator {
            Ok(enumerator) => {
                if let Err(e) = unsafe { enumerator.RegisterEndpointNotificationCallback(&client) } {
                    eprintln!("register notification client failed: {e}");
                }
            }
            Err(e) => eprintln!("watcher COM init failed: {e}"),
        }
        loop {
            std::thread::park();
        }
    });
    Ok(())
}
