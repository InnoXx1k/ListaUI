//! Temperature of the graphics card, the same number as in Task Manager. That
//! of the processor is only for drivers.

use windows::Wdk::Graphics::Direct3D::*;

/// Celsius; None when no card tells it.
pub fn graphics() -> Option<u32> {
    const MOST: usize = 16;
    let mut adapters = [D3DKMT_ADAPTERINFO::default(); MOST];
    let mut list = D3DKMT_ENUMADAPTERS2 {
        NumAdapters: MOST as u32,
        pAdapters: adapters.as_mut_ptr(),
    };
    if unsafe { D3DKMTEnumAdapters2(&mut list) }.is_err() {
        return None;
    }
    let found = &adapters[..list.NumAdapters as usize];
    let warmest = found
        .iter()
        .filter_map(|one| temperature(one.hAdapter))
        .max();
    for adapter in found {
        let adapter = D3DKMT_CLOSEADAPTER {
            hAdapter: adapter.hAdapter,
        };
        // Fails only for an adapter that is not open.
        let _ = unsafe { D3DKMTCloseAdapter(&adapter) };
    }
    warmest
}

fn temperature(adapter: u32) -> Option<u32> {
    let mut data = D3DKMT_ADAPTER_PERFDATA::default();
    let mut question = D3DKMT_QUERYADAPTERINFO {
        hAdapter: adapter,
        Type: KMTQAITYPE_ADAPTERPERFDATA,
        pPrivateDriverData: &raw mut data as *mut _,
        PrivateDriverDataSize: size_of::<D3DKMT_ADAPTER_PERFDATA>() as u32,
    };
    unsafe { D3DKMTQueryAdapterInfo(&mut question) }.ok().ok()?;
    // Comes in tenths; cards that do not know it say zero.
    Some(data.Temperature / 10).filter(|degrees| *degrees > 0)
}
