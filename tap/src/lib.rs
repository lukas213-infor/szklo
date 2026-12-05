//! szklo_tap.dll – ładowana do explorer.exe przez `InitializeXamlDiagnosticsEx`.
//!
//! W Windows 11 pasek zadań rysuje własne, nieprzezroczyste tło XAML
//! (`Taskbar.TaskbarBackground > Grid > Rectangle#BackgroundFill` i linię `#BackgroundStroke`),
//! które przykrywa efekt szkła nakładany przez szklo.exe. Ta biblioteka ukrywa te dwa
//! prostokąty (Opacity = 0) albo przywraca je (Opacity = 1).
//!
//! Tak samo działają TranslucentTB (ExplorerTAP) i Windhawk (Taskbar Styler).
//! Tryb wybiera szklo.exe przez "dane inicjalizacyjne": "ukryj" albo "przywroc".

#![allow(non_snake_case)]

use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

use windows::core::{Interface, GUID, HRESULT};
use windows::UI::Xaml::UIElement;
use windows::Win32::Foundation::{
    BOOL, CLASS_E_CLASSNOTAVAILABLE, CLASS_E_NOAGGREGATION, E_FAIL, E_POINTER, S_FALSE,
};
use windows::Win32::System::Com::{IClassFactory, IClassFactory_Impl};
use windows::Win32::System::Ole::{IObjectWithSite, IObjectWithSite_Impl};
use windows::Win32::UI::Xaml::Diagnostics::{
    IVisualTreeService3, IVisualTreeServiceCallback, IVisualTreeServiceCallback2,
    IVisualTreeServiceCallback2_Impl, IVisualTreeServiceCallback_Impl, IXamlDiagnostics,
    ParentChildRelation, VisualElement, VisualElementState, VisualMutationType,
};
use windows_core::{implement, IUnknown, Ref, PCWSTR};

/// Ten sam identyfikator jest w src/tlo.rs programu głównego.
pub const CLSID_SZKLO_TAP: GUID = GUID::from_u128(0x5a1c_7b3e_2d4f_4e8a_9b61_c0d2_e3f4_a5b6);

/// true = tło paska ukryte, false = systemowe. Wspólne dla wszystkich połączeń w tym procesie.
static UKRYWAJ: AtomicBool = AtomicBool::new(true);

/// Uchwyt elementu -> (typ, uchwyt rodzica). Potrzebne, żeby sprawdzić, że prostokąt
/// naprawdę należy do tła paska, a nie do czegoś innego w Explorerze.
fn drzewo() -> &'static Mutex<HashMap<u64, (String, u64)>> {
    static D: OnceLock<Mutex<HashMap<u64, (String, u64)>>> = OnceLock::new();
    D.get_or_init(|| Mutex::new(HashMap::new()))
}

// ---------------- Eksporty DLL wymagane przez COM ----------------

#[no_mangle]
pub unsafe extern "system" fn DllGetClassObject(
    rclsid: *const GUID,
    riid: *const GUID,
    ppv: *mut *mut c_void,
) -> HRESULT {
    if ppv.is_null() || rclsid.is_null() || riid.is_null() {
        return E_POINTER;
    }
    *ppv = std::ptr::null_mut();
    if *rclsid != CLSID_SZKLO_TAP {
        return CLASS_E_CLASSNOTAVAILABLE;
    }
    let fabryka: IClassFactory = Fabryka.into();
    fabryka.query(riid, ppv)
}

#[no_mangle]
pub extern "system" fn DllCanUnloadNow() -> HRESULT {
    // Zostajemy załadowani, dopóki Explorer działa.
    S_FALSE
}

// ---------------- Fabryka obiektów ----------------

#[implement(IClassFactory)]
struct Fabryka;

impl IClassFactory_Impl for Fabryka_Impl {
    fn CreateInstance(
        &self,
        punkouter: Ref<'_, IUnknown>,
        riid: *const GUID,
        ppvobject: *mut *mut c_void,
    ) -> windows_core::Result<()> {
        if punkouter.is_some() {
            return Err(CLASS_E_NOAGGREGATION.into());
        }
        let tap: IObjectWithSite = Tap { site: Mutex::new(None) }.into();
        unsafe { tap.query(riid, ppvobject).ok() }
    }

    fn LockServer(&self, _flock: BOOL) -> windows_core::Result<()> {
        Ok(())
    }
}

// ---------------- Obiekt TAP ----------------

#[implement(IObjectWithSite, IVisualTreeServiceCallback2)]
struct Tap {
    site: Mutex<Option<IXamlDiagnostics>>,
}

/// Surowe wskaźniki COM przekazywane do osobnego wątku.
struct DoWatku(*mut c_void, *mut c_void);
unsafe impl Send for DoWatku {}

impl IObjectWithSite_Impl for Tap_Impl {
    fn SetSite(&self, punksite: Ref<'_, IUnknown>) -> windows_core::Result<()> {
        let Some(site) = punksite.as_ref() else {
            *self.site.lock().unwrap() = None;
            return Ok(());
        };
        let diag: IXamlDiagnostics = site.cast()?;
        let dane = unsafe { diag.GetInitializationData() }
            .map(|b| b.to_string())
            .unwrap_or_default();
        UKRYWAJ.store(dane.trim() != "przywroc", Ordering::SeqCst);
        *self.site.lock().unwrap() = Some(diag.clone());

        // AdviseVisualTreeChange wywołane w tym wątku zawiesza Explorera,
        // dlatego (jak w TranslucentTB i Windhawk) robimy to z osobnego wątku.
        let usluga: IVisualTreeService3 = diag.cast()?;
        let callback: IVisualTreeServiceCallback = self.to_interface::<IVisualTreeServiceCallback2>().cast()?;
        let w = DoWatku(usluga.into_raw(), callback.into_raw());
        std::thread::spawn(move || {
            let w = w;
            // SAFETY: wskaźniki pochodzą z into_raw powyżej; from_raw przejmuje ich referencje.
            unsafe {
                let usluga = IVisualTreeService3::from_raw(w.0);
                let callback = IVisualTreeServiceCallback::from_raw(w.1);
                let _ = usluga.AdviseVisualTreeChange(&callback);
            }
        });
        Ok(())
    }

    fn GetSite(&self, riid: *const GUID, ppvsite: *mut *mut c_void) -> windows_core::Result<()> {
        match self.site.lock().unwrap().as_ref() {
            Some(s) => unsafe { s.query(riid, ppvsite).ok() },
            None => Err(E_FAIL.into()),
        }
    }
}

impl IVisualTreeServiceCallback_Impl for Tap_Impl {
    fn OnVisualTreeChange(
        &self,
        relation: &ParentChildRelation,
        element: &VisualElement,
        mutationtype: VisualMutationType,
    ) -> windows_core::Result<()> {
        // Błędy ignorujemy – nie wolno wywrócić Explorera.
        let _ = self.obsluz(relation.Parent, element, mutationtype);
        Ok(())
    }
}

impl IVisualTreeServiceCallback2_Impl for Tap_Impl {
    fn OnElementStateChanged(
        &self,
        _element: u64,
        _elementstate: VisualElementState,
        _context: &PCWSTR,
    ) -> windows_core::Result<()> {
        Ok(())
    }
}

impl Tap_Impl {
    fn obsluz(
        &self,
        rodzic: u64,
        element: &VisualElement,
        mutacja: VisualMutationType,
    ) -> windows_core::Result<()> {
        let uchwyt = element.Handle;
        let mut drzewo = drzewo().lock().unwrap();
        if mutacja.0 == 1 {
            // Remove
            drzewo.remove(&uchwyt);
            return Ok(());
        }
        let typ = element.Type.to_string();
        let nazwa = element.Name.to_string();
        drzewo.insert(uchwyt, (typ.clone(), rodzic));

        let to_tlo = typ == "Windows.UI.Xaml.Shapes.Rectangle"
            && (nazwa == "BackgroundFill" || nazwa == "BackgroundStroke");
        if !to_tlo {
            return Ok(());
        }
        // Rectangle -> Grid -> Taskbar.TaskbarBackground
        let dziadek = drzewo.get(&rodzic).map(|(_, p)| *p);
        let pasuje = match dziadek.and_then(|d| drzewo.get(&d)) {
            Some((t, _)) => t.contains("TaskbarBackground"),
            None => true, // brak informacji – nazwy są wystarczająco charakterystyczne
        };
        drop(drzewo);
        if !pasuje {
            return Ok(());
        }

        let diag = self.site.lock().unwrap().clone().ok_or(windows_core::Error::from(E_FAIL))?;
        let obiekt = unsafe { diag.GetIInspectableFromHandle(uchwyt)? };
        let el: UIElement = obiekt.cast()?;
        let ukryj = UKRYWAJ.load(Ordering::SeqCst);
        el.SetOpacity(if ukryj { 0.0 } else { 1.0 })?;
        Ok(())
    }
}
