//! szklo_tap.dll – ładowana do explorer.exe przez `InitializeXamlDiagnosticsEx`.
//!
//! W Windows 11 pasek zadań rysuje własne, nieprzezroczyste tło XAML
//! (`Taskbar.TaskbarBackground > Grid > Rectangle#BackgroundFill` i linię `#BackgroundStroke`),
//! które przykrywa efekt szkła nakładany przez szklo.exe. Ta biblioteka ukrywa te dwa
//! prostokąty (Opacity = 0) albo przywraca je (Opacity = 1).
//! Tak samo działają TranslucentTB (ExplorerTAP) i Windhawk (Taskbar Styler).
//!
//! Interfejsy COM są zadeklarowane ręcznie według xamlom.h (Windows SDK), bez zewnętrznych crate'ów.
//! Zasada nadrzędna: nigdy nie wywrócić Explorera – każdy błąd oznacza po prostu "nic nie rób".

#![allow(non_snake_case, clippy::missing_safety_doc)]

use std::collections::HashMap;
use std::ffi::c_void;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock};

type HRESULT = i32;
const S_OK: HRESULT = 0;
const S_FALSE: HRESULT = 1;
const E_NOINTERFACE: HRESULT = 0x8000_4002_u32 as i32;
const E_POINTER: HRESULT = 0x8000_4003_u32 as i32;
const E_FAIL: HRESULT = 0x8000_4005_u32 as i32;
const CLASS_E_NOAGGREGATION: HRESULT = 0x8004_0110_u32 as i32;
const CLASS_E_CLASSNOTAVAILABLE: HRESULT = 0x8004_0111_u32 as i32;

#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct GUID {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

const fn guid(d1: u32, d2: u16, d3: u16, d4: [u8; 8]) -> GUID {
    GUID { data1: d1, data2: d2, data3: d3, data4: d4 }
}

/// Ten sam identyfikator jest w src/tlo.rs programu głównego.
pub const CLSID_SZKLO_TAP: GUID =
    guid(0x5a1c_7b3e, 0x2d4f, 0x4e8a, [0x9b, 0x61, 0xc0, 0xd2, 0xe3, 0xf4, 0xa5, 0xb6]);

const IID_IUNKNOWN: GUID = guid(0, 0, 0, [0xC0, 0, 0, 0, 0, 0, 0, 0x46]);
const IID_ICLASSFACTORY: GUID = guid(1, 0, 0, [0xC0, 0, 0, 0, 0, 0, 0, 0x46]);
const IID_IOBJECTWITHSITE: GUID =
    guid(0xFC48_01A3, 0x2BA9, 0x11CF, [0xA2, 0x29, 0x00, 0xAA, 0x00, 0x3D, 0x73, 0x52]);
// xamlom.h
const IID_IXAMLDIAGNOSTICS: GUID =
    guid(0x18C9_E2B6, 0x3F43, 0x4116, [0x9F, 0x2B, 0xFF, 0x93, 0x5D, 0x77, 0x70, 0xD2]);
const IID_IVISUALTREESERVICE: GUID =
    guid(0xA593_B11A, 0xD17F, 0x48BB, [0x8F, 0x66, 0x83, 0x91, 0x07, 0x31, 0xC8, 0xA5]);
const IID_IVISUALTREESERVICECALLBACK: GUID =
    guid(0xAA7A_8931, 0x80E4, 0x4FEC, [0x8F, 0x3B, 0x55, 0x3F, 0x87, 0xB4, 0x96, 0x6E]);
const IID_IVISUALTREESERVICECALLBACK2: GUID =
    guid(0xBAD9_EB88, 0xAE77, 0x4397, [0xB9, 0x48, 0x5F, 0xA2, 0xDB, 0x0A, 0x19, 0xEA]);
// Windows.UI.Xaml.IUIElement
const IID_IUIELEMENT: GUID =
    guid(0x676D_0BE9, 0xB65C, 0x41C6, [0xBA, 0x40, 0x58, 0xCF, 0x87, 0xF2, 0x01, 0xC1]);

// Numery metod w tablicach wirtualnych (vtable).
const QUERY_INTERFACE: usize = 0;
const RELEASE: usize = 2;
const XAMLDIAG_GET_IINSPECTABLE_FROM_HANDLE: usize = 6;
const XAMLDIAG_GET_INITIALIZATION_DATA: usize = 10;
const VISUALTREE_ADVISE: usize = 3;
// IUIElement: IUnknown(3) + IInspectable(3), potem DesiredSize, AllowDrop(get/put), Opacity(get/put)
const UIELEMENT_GET_OPACITY: usize = 9;
const UIELEMENT_PUT_OPACITY: usize = 10;

type BSTR = *mut u16;

#[repr(C)]
pub struct SourceInfo {
    pub FileName: BSTR,
    pub LineNumber: u32,
    pub ColumnNumber: u32,
    pub CharPosition: u32,
    pub Hash: BSTR,
}

#[repr(C)]
pub struct ParentChildRelation {
    pub Parent: u64,
    pub Child: u64,
    pub ChildIndex: u32,
}

#[repr(C)]
pub struct VisualElement {
    pub Handle: u64,
    pub SrcInfo: SourceInfo,
    pub Type: BSTR,
    pub Name: BSTR,
    pub NumChildren: u32,
}

#[cfg(windows)]
#[link(name = "oleaut32")]
extern "system" {
    fn SysFreeString(s: BSTR);
}

/// Atrapa na potrzeby testów poza Windowsem (tam nie ma oleaut32).
#[cfg(not(windows))]
unsafe fn SysFreeString(_s: BSTR) {}

// ---------------- Pomocnicze wywołania COM ----------------

/// Pobiera wskaźnik metody `nr` z tablicy wirtualnej obiektu COM.
unsafe fn metoda(obiekt: *mut c_void, nr: usize) -> usize {
    let vtbl = *(obiekt as *const *const usize);
    *vtbl.add(nr)
}

unsafe fn query(obiekt: *mut c_void, iid: &GUID) -> Option<*mut c_void> {
    if obiekt.is_null() {
        return None;
    }
    type F = unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT;
    let f: F = std::mem::transmute(metoda(obiekt, QUERY_INTERFACE));
    let mut wynik = null_mut();
    if f(obiekt, iid, &mut wynik) >= 0 && !wynik.is_null() {
        Some(wynik)
    } else {
        None
    }
}

unsafe fn release(obiekt: *mut c_void) {
    if !obiekt.is_null() {
        type F = unsafe extern "system" fn(*mut c_void) -> u32;
        let f: F = std::mem::transmute(metoda(obiekt, RELEASE));
        f(obiekt);
    }
}

/// BSTR -> String (BSTR ma długość w bajtach zapisaną tuż przed tekstem).
unsafe fn tekst(b: BSTR) -> String {
    if b.is_null() {
        return String::new();
    }
    let bajty = *(b as *const u32).sub(1) as usize;
    String::from_utf16_lossy(std::slice::from_raw_parts(b, bajty / 2))
}

// ---------------- Stan wspólny ----------------

/// true = tło paska ukryte, false = systemowe. Wspólne dla wszystkich połączeń w Explorerze.
static UKRYWAJ: AtomicBool = AtomicBool::new(true);

/// Uchwyt elementu -> (typ, uchwyt rodzica). Pozwala sprawdzić, że prostokąt
/// naprawdę należy do tła paska.
fn drzewo() -> &'static Mutex<HashMap<u64, (String, u64)>> {
    static D: OnceLock<Mutex<HashMap<u64, (String, u64)>>> = OnceLock::new();
    D.get_or_init(|| Mutex::new(HashMap::new()))
}

// ---------------- Eksporty DLL ----------------

#[no_mangle]
pub unsafe extern "system" fn DllGetClassObject(
    rclsid: *const GUID,
    riid: *const GUID,
    ppv: *mut *mut c_void,
) -> HRESULT {
    if ppv.is_null() || rclsid.is_null() || riid.is_null() {
        return E_POINTER;
    }
    *ppv = null_mut();
    if *rclsid != CLSID_SZKLO_TAP {
        return CLASS_E_CLASSNOTAVAILABLE;
    }
    if *riid == IID_IUNKNOWN || *riid == IID_ICLASSFACTORY {
        *ppv = &FABRYKA as *const Fabryka as *mut c_void;
        S_OK
    } else {
        E_NOINTERFACE
    }
}

#[no_mangle]
pub extern "system" fn DllCanUnloadNow() -> HRESULT {
    S_FALSE // zostajemy w pamięci, dopóki działa Explorer
}

// ---------------- Fabryka (statyczna, bez licznika referencji) ----------------

#[repr(C)]
struct FabrykaVtbl {
    QueryInterface: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
    AddRef: unsafe extern "system" fn(*mut c_void) -> u32,
    Release: unsafe extern "system" fn(*mut c_void) -> u32,
    CreateInstance:
        unsafe extern "system" fn(*mut c_void, *mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
    LockServer: unsafe extern "system" fn(*mut c_void, i32) -> HRESULT,
}

#[repr(C)]
struct Fabryka {
    vtbl: &'static FabrykaVtbl,
}

static FABRYKA_VTBL: FabrykaVtbl = FabrykaVtbl {
    QueryInterface: fabryka_qi,
    AddRef: fabryka_ref,
    Release: fabryka_ref,
    CreateInstance: fabryka_create,
    LockServer: fabryka_lock,
};
static FABRYKA: Fabryka = Fabryka { vtbl: &FABRYKA_VTBL };

unsafe extern "system" fn fabryka_qi(this: *mut c_void, riid: *const GUID, ppv: *mut *mut c_void) -> HRESULT {
    if ppv.is_null() || riid.is_null() {
        return E_POINTER;
    }
    if *riid == IID_IUNKNOWN || *riid == IID_ICLASSFACTORY {
        *ppv = this;
        S_OK
    } else {
        *ppv = null_mut();
        E_NOINTERFACE
    }
}

unsafe extern "system" fn fabryka_ref(_this: *mut c_void) -> u32 {
    1
}

unsafe extern "system" fn fabryka_lock(_this: *mut c_void, _lock: i32) -> HRESULT {
    S_OK
}

unsafe extern "system" fn fabryka_create(
    _this: *mut c_void,
    outer: *mut c_void,
    riid: *const GUID,
    ppv: *mut *mut c_void,
) -> HRESULT {
    if ppv.is_null() || riid.is_null() {
        return E_POINTER;
    }
    *ppv = null_mut();
    if !outer.is_null() {
        return CLASS_E_NOAGGREGATION;
    }
    let tap = Box::into_raw(Box::new(Tap {
        vtbl_site: &SITE_VTBL,
        vtbl_callback: &CALLBACK_VTBL,
        referencje: AtomicU32::new(1),
        diag: AtomicPtr::new(null_mut()),
    }));
    let hr = tap_qi(tap.cast(), riid, ppv);
    tap_release(tap.cast()); // oddaj referencję startową (zostaje ta z QI, jeśli się udało)
    hr
}

// ---------------- Obiekt TAP: IObjectWithSite + IVisualTreeServiceCallback2 ----------------

#[repr(C)]
struct SiteVtbl {
    QueryInterface: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
    AddRef: unsafe extern "system" fn(*mut c_void) -> u32,
    Release: unsafe extern "system" fn(*mut c_void) -> u32,
    SetSite: unsafe extern "system" fn(*mut c_void, *mut c_void) -> HRESULT,
    GetSite: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
}

#[repr(C)]
struct CallbackVtbl {
    QueryInterface: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
    AddRef: unsafe extern "system" fn(*mut c_void) -> u32,
    Release: unsafe extern "system" fn(*mut c_void) -> u32,
    OnVisualTreeChange:
        unsafe extern "system" fn(*mut c_void, ParentChildRelation, VisualElement, i32) -> HRESULT,
    OnElementStateChanged: unsafe extern "system" fn(*mut c_void, u64, i32, *const u16) -> HRESULT,
}

/// Jeden obiekt, dwa interfejsy: wskaźnik na pole `vtbl_site` to IObjectWithSite,
/// a na pole `vtbl_callback` – IVisualTreeServiceCallback(2).
#[repr(C)]
struct Tap {
    vtbl_site: &'static SiteVtbl,
    vtbl_callback: &'static CallbackVtbl,
    referencje: AtomicU32,
    /// IXamlDiagnostics* (z dodaną referencją) albo null.
    diag: AtomicPtr<c_void>,
}

static SITE_VTBL: SiteVtbl = SiteVtbl {
    QueryInterface: tap_qi,
    AddRef: tap_addref,
    Release: tap_release,
    SetSite: tap_set_site,
    GetSite: tap_get_site,
};

static CALLBACK_VTBL: CallbackVtbl = CallbackVtbl {
    QueryInterface: cb_qi,
    AddRef: cb_addref,
    Release: cb_release,
    OnVisualTreeChange: cb_on_visual_tree_change,
    OnElementStateChanged: cb_on_element_state_changed,
};

const PRZESUNIECIE_CALLBACK: usize = std::mem::size_of::<usize>();

/// Wskaźnik interfejsu callback -> początek obiektu.
unsafe fn z_callback(this: *mut c_void) -> *mut Tap {
    (this as *mut u8).sub(PRZESUNIECIE_CALLBACK) as *mut Tap
}

unsafe fn jako_callback(tap: *mut Tap) -> *mut c_void {
    (tap as *mut u8).add(PRZESUNIECIE_CALLBACK) as *mut c_void
}

unsafe extern "system" fn tap_qi(this: *mut c_void, riid: *const GUID, ppv: *mut *mut c_void) -> HRESULT {
    if ppv.is_null() || riid.is_null() {
        return E_POINTER;
    }
    let tap = this as *mut Tap;
    let iid = *riid;
    let wynik = if iid == IID_IUNKNOWN || iid == IID_IOBJECTWITHSITE {
        this
    } else if iid == IID_IVISUALTREESERVICECALLBACK || iid == IID_IVISUALTREESERVICECALLBACK2 {
        jako_callback(tap)
    } else {
        *ppv = null_mut();
        return E_NOINTERFACE;
    };
    (*tap).referencje.fetch_add(1, Ordering::SeqCst);
    *ppv = wynik;
    S_OK
}

unsafe extern "system" fn tap_addref(this: *mut c_void) -> u32 {
    (*(this as *mut Tap)).referencje.fetch_add(1, Ordering::SeqCst) + 1
}

unsafe extern "system" fn tap_release(this: *mut c_void) -> u32 {
    let tap = this as *mut Tap;
    let zostalo = (*tap).referencje.fetch_sub(1, Ordering::SeqCst) - 1;
    if zostalo == 0 {
        release((*tap).diag.swap(null_mut(), Ordering::SeqCst));
        drop(Box::from_raw(tap));
    }
    zostalo
}

unsafe extern "system" fn cb_qi(this: *mut c_void, riid: *const GUID, ppv: *mut *mut c_void) -> HRESULT {
    tap_qi(z_callback(this).cast(), riid, ppv)
}

unsafe extern "system" fn cb_addref(this: *mut c_void) -> u32 {
    tap_addref(z_callback(this).cast())
}

unsafe extern "system" fn cb_release(this: *mut c_void) -> u32 {
    tap_release(z_callback(this).cast())
}

/// Surowe wskaźniki przekazywane do osobnego wątku.
struct DoWatku {
    usluga: *mut c_void,
    tap: *mut Tap,
}
unsafe impl Send for DoWatku {}

unsafe extern "system" fn tap_set_site(this: *mut c_void, site: *mut c_void) -> HRESULT {
    let tap = this as *mut Tap;
    if site.is_null() {
        release((*tap).diag.swap(null_mut(), Ordering::SeqCst));
        return S_OK;
    }
    let Some(diag) = query(site, &IID_IXAMLDIAGNOSTICS) else {
        return E_FAIL;
    };
    release((*tap).diag.swap(diag, Ordering::SeqCst));

    // Tryb ("ukryj" / "przywroc") przekazany przez szklo.exe.
    type GetInitData = unsafe extern "system" fn(*mut c_void, *mut BSTR) -> HRESULT;
    let f: GetInitData = std::mem::transmute(metoda(diag, XAMLDIAG_GET_INITIALIZATION_DATA));
    let mut dane: BSTR = null_mut();
    if f(diag, &mut dane) >= 0 && !dane.is_null() {
        let tryb = tekst(dane);
        SysFreeString(dane);
        UKRYWAJ.store(tryb.trim() != "przywroc", Ordering::SeqCst);
    }

    // AdviseVisualTreeChange wywołane w tym wątku zawiesza Explorera,
    // dlatego (jak TranslucentTB i Windhawk) robimy to z osobnego wątku.
    let Some(usluga) = query(diag, &IID_IVISUALTREESERVICE) else {
        return E_FAIL;
    };
    tap_addref(this); // referencja dla wątku
    let w = DoWatku { usluga, tap };
    std::thread::spawn(move || {
        let w = w;
        // SAFETY: oba wskaźniki mają dodane referencje, zwalniamy je na końcu.
        unsafe {
            type Advise = unsafe extern "system" fn(*mut c_void, *mut c_void) -> HRESULT;
            let advise: Advise = std::mem::transmute(metoda(w.usluga, VISUALTREE_ADVISE));
            advise(w.usluga, jako_callback(w.tap));
            release(w.usluga);
            tap_release(w.tap.cast());
        }
    });
    S_OK
}

unsafe extern "system" fn tap_get_site(this: *mut c_void, riid: *const GUID, ppv: *mut *mut c_void) -> HRESULT {
    if ppv.is_null() || riid.is_null() {
        return E_POINTER;
    }
    *ppv = null_mut();
    let diag = (*(this as *mut Tap)).diag.load(Ordering::SeqCst);
    match query(diag, &*riid) {
        Some(p) => {
            *ppv = p;
            S_OK
        }
        None => E_FAIL,
    }
}

unsafe extern "system" fn cb_on_element_state_changed(
    _this: *mut c_void,
    _element: u64,
    _state: i32,
    _context: *const u16,
) -> HRESULT {
    S_OK
}

unsafe extern "system" fn cb_on_visual_tree_change(
    this: *mut c_void,
    relacja: ParentChildRelation,
    element: VisualElement,
    mutacja: i32,
) -> HRESULT {
    let tap = z_callback(this);
    obsluz(tap, relacja.Parent, &element, mutacja);
    S_OK // błędy ignorujemy – nie wolno przeszkadzać Explorerowi
}

unsafe fn obsluz(tap: *mut Tap, rodzic: u64, element: &VisualElement, mutacja: i32) {
    let uchwyt = element.Handle;
    let Ok(mut drzewo) = drzewo().lock() else { return };
    if mutacja == 1 {
        // Remove
        drzewo.remove(&uchwyt);
        return;
    }
    let typ = tekst(element.Type);
    let nazwa = tekst(element.Name);
    let to_tlo = typ == "Windows.UI.Xaml.Shapes.Rectangle"
        && (nazwa == "BackgroundFill" || nazwa == "BackgroundStroke");
    drzewo.insert(uchwyt, (typ, rodzic));
    if !to_tlo {
        return;
    }
    // Rectangle -> Grid -> Taskbar.TaskbarBackground
    let dziadek = drzewo.get(&rodzic).map(|(_, p)| *p);
    let pasuje = match dziadek.and_then(|d| drzewo.get(&d)) {
        Some((t, _)) => t.contains("TaskbarBackground"),
        None => true, // brak informacji – te nazwy są charakterystyczne dla tła paska
    };
    drop(drzewo);
    if pasuje {
        let krycie = if UKRYWAJ.load(Ordering::SeqCst) { 0.0 } else { 1.0 };
        ustaw_krycie((*tap).diag.load(Ordering::SeqCst), uchwyt, krycie);
    }
}

/// Ustawia Opacity elementu XAML o podanym uchwycie.
unsafe fn ustaw_krycie(diag: *mut c_void, uchwyt: u64, krycie: f64) {
    if diag.is_null() {
        return;
    }
    type FromHandle = unsafe extern "system" fn(*mut c_void, u64, *mut *mut c_void) -> HRESULT;
    let f: FromHandle = std::mem::transmute(metoda(diag, XAMLDIAG_GET_IINSPECTABLE_FROM_HANDLE));
    let mut obiekt = null_mut();
    if f(diag, uchwyt, &mut obiekt) < 0 || obiekt.is_null() {
        return;
    }
    if let Some(el) = query(obiekt, &IID_IUIELEMENT) {
        type Get = unsafe extern "system" fn(*mut c_void, *mut f64) -> HRESULT;
        type Put = unsafe extern "system" fn(*mut c_void, f64) -> HRESULT;
        let get: Get = std::mem::transmute(metoda(el, UIELEMENT_GET_OPACITY));
        // Zabezpieczenie: najpierw odczyt. Jeśli wynik nie wygląda na krycie (0..1),
        // to znaczy, że układ interfejsu jest inny niż oczekiwany – wtedy nic nie zmieniamy.
        let mut obecne = -1.0f64;
        if get(el, &mut obecne) >= 0 && (0.0..=1.0).contains(&obecne) {
            let put: Put = std::mem::transmute(metoda(el, UIELEMENT_PUT_OPACITY));
            put(el, krycie);
        }
        release(el);
    }
    release(obiekt);
}

#[cfg(all(test, target_pointer_width = "64"))]
mod testy {
    use super::*;

    #[test]
    fn uklad_struktur_jak_w_xamlom_h() {
        assert_eq!(std::mem::size_of::<SourceInfo>(), 32);
        assert_eq!(std::mem::size_of::<VisualElement>(), 64);
        assert_eq!(std::mem::size_of::<ParentChildRelation>(), 24);
        assert_eq!(std::mem::offset_of!(Tap, vtbl_callback), PRZESUNIECIE_CALLBACK);
    }

    #[test]
    fn tekst_z_bstr() {
        // BSTR: [długość w bajtach: u32][znaki UTF-16][0]
        let mut bufor: Vec<u16> = vec![0, 0];
        bufor.extend("BackgroundFill".encode_utf16());
        bufor.push(0);
        let dl = (("BackgroundFill".len() * 2) as u32).to_le_bytes();
        bufor[0] = u16::from_le_bytes([dl[0], dl[1]]);
        bufor[1] = u16::from_le_bytes([dl[2], dl[3]]);
        let s = unsafe { tekst(bufor.as_mut_ptr().add(2)) };
        assert_eq!(s, "BackgroundFill");
    }

    #[test]
    fn fabryka_tworzy_obiekt_z_dwoma_interfejsami() {
        unsafe {
            let mut fab = null_mut();
            assert_eq!(DllGetClassObject(&CLSID_SZKLO_TAP, &IID_ICLASSFACTORY, &mut fab), S_OK);
            let mut site = null_mut();
            let hr = fabryka_create(fab, null_mut(), &IID_IOBJECTWITHSITE, &mut site);
            assert_eq!(hr, S_OK);
            let cb = query(site, &IID_IVISUALTREESERVICECALLBACK2).expect("callback");
            // Z interfejsu callback da się wrócić do IObjectWithSite (ten sam obiekt).
            let znowu = query(cb, &IID_IOBJECTWITHSITE).expect("site");
            assert_eq!(znowu, site);
            assert_eq!((*(site as *mut Tap)).referencje.load(Ordering::SeqCst), 3);
            release(znowu);
            release(cb);
            release(site); // licznik 0 -> zwolnienie
            let mut zly = null_mut();
            assert_eq!(DllGetClassObject(&IID_IUNKNOWN, &IID_ICLASSFACTORY, &mut zly), CLASS_E_CLASSNOTAVAILABLE);
        }
    }
}
