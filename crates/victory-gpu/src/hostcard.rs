//! What the front end needs to know about this PC before the device exists:
//! the card the host device will be made on, and the RAM installed.
//! Sizes and the card's product name only; nothing that identifies the PC.

use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory2, DXGI_ADAPTER_FLAG_SOFTWARE, DXGI_CREATE_FACTORY_FLAGS, IDXGIFactory4,
};
use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

/// The PCI vendor id of Intel.
pub const INTEL: u32 = 0x8086;

/// A hardware adapter as DXGI describes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HostCard {
    /// The product name, e.g. "Intel(R) Arc(TM) A770 Graphics".
    pub name: String,
    pub vendor_id: u32,
    pub device_id: u32,
    /// Dedicated VRAM in bytes.
    pub dedicated_bytes: u64,
}

/// The first hardware adapter: the one the host device is made on when no
/// adapter is named (`D3D12CreateDevice(None, ..)`).
pub fn first_hardware_adapter() -> Option<HostCard> {
    // SAFETY: plain DXGI enumeration; nothing is kept.
    unsafe {
        let factory = CreateDXGIFactory2::<IDXGIFactory4>(DXGI_CREATE_FACTORY_FLAGS(0)).ok()?;
        let mut index = 0u32;
        while let Ok(adapter) = factory.EnumAdapters1(index) {
            index += 1;
            let Ok(desc) = adapter.GetDesc1() else {
                continue;
            };
            if desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 {
                continue;
            }
            let end = desc.Description.iter().position(|&c| c == 0).unwrap_or(desc.Description.len());
            return Some(HostCard {
                name: String::from_utf16_lossy(&desc.Description[..end]),
                vendor_id: desc.VendorId,
                device_id: desc.DeviceId,
                dedicated_bytes: desc.DedicatedVideoMemory as u64,
            });
        }
        None
    }
}

/// Physical RAM installed, in bytes.
pub fn host_ram_total() -> Option<u64> {
    // SAFETY: the API fills a correctly sized structure.
    let mut status: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    status.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
    (unsafe { GlobalMemoryStatusEx(&mut status) } != 0).then_some(status.ullTotalPhys)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn this_pc_has_ram_and_any_card_found_is_hardware_with_a_name() {
        assert!(host_ram_total().is_some_and(|b| b > 0));
        if let Some(card) = first_hardware_adapter() {
            assert!(!card.name.is_empty());
            assert!(!card.name.contains('\0'));
        }
    }
}
