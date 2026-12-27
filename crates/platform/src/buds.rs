//! Bluetooth headphones: which are connected, how full they are, and connecting them to this computer.
//!
//! Windows says when one comes or goes. Apple's tell their levels to everybody around, and only while such a pair is
//! connected does anybody listen.
use crate::Post;
use smooth_core::buds::{Buds, Follow, Heard, APPLE, HEAD};
use std::collections::HashMap;
use std::sync::mpsc::{channel, Sender};
use windows::core::*;
use windows::Devices::Bluetooth::Advertisement::*;
use windows::Devices::Bluetooth::BluetoothDevice;
use windows::Devices::Enumeration::*;
use windows::Foundation::{IPropertyValue, TypedEventHandler};
use windows::Storage::Streams::DataReader;
use windows::Win32::Media::Audio::*;
use windows::Win32::Media::KernelStreaming::{IKsControl, KSIDENTIFIER, KSIDENTIFIER_0, KSIDENTIFIER_0_0};
use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_ALL, STGM_READ};

#[derive(Clone, Debug, PartialEq)]
pub struct Headset {
    /// The number Windows gives to all parts of one thing.
    pub container: u128,
    pub name: String,
    /// Apple's number for it, if it is one of theirs.
    pub model: Option<u16>,
    /// What Windows knows, for all the others.
    pub battery: Option<u8>,
    pub buds: Option<Buds>,
}
impl Headset {
    /// What is left, in percent.
    pub fn percent(&self) -> Option<u8> {
        self.buds.as_ref().and_then(|b| b.lowest()).or(self.battery)
    }
}

/// Headphones this computer knows, but that are not connected to it now.
#[derive(Clone, Debug, PartialEq)]
pub struct Known {
    pub container: u128,
    pub name: String,
    pub model: Option<u16>,
}
/// In use last comes first, and Apple's before the others.
fn order(mut all: Vec<Known>, used: &[u128]) -> Vec<Known> {
    all.sort_by_key(|k| (used.iter().rposition(|u| *u == k.container).map_or(usize::MAX, |i| used.len() - i), k.model.is_none()));
    let mut seen = vec![];
    all.retain(|k| {
        !seen.contains(&k.container) && {
            seen.push(k.container);
            true
        }
    });
    all
}

pub enum Cmd {
    /// Ask again how full it is.
    Refresh,
    /// Bring headphones to this computer, or let them go.
    Connect(u128, bool),
    Paired(String, Option<String>, Option<bool>, Option<u128>),
    Unpaired(String),
    Listed,
    Heard(u64, i16, Heard),
}

struct Paired {
    id: String,
    name: String,
    on: bool,
    container: u128,
}

fn properties(m: &windows_collections::IMapView<HSTRING, IInspectable>) -> (Option<bool>, Option<u128>) {
    let value = |k: &HSTRING| m.Lookup(k).ok()?.cast::<IPropertyValue>().ok();
    (value(CONNECTED).and_then(|v| v.GetBoolean().ok()), value(CONTAINER).and_then(|v| v.GetGuid().ok()).map(|g| g.to_u128()))
}
const CONNECTED: &HSTRING = h!("System.Devices.Aep.IsConnected");
const CONTAINER: &HSTRING = h!("System.Devices.Aep.ContainerId");

/// Tell of all paired devices, now and whenever one of them changes.
fn watch(tx: &Sender<Cmd>) -> Result<DeviceWatcher> {
    let props: windows_collections::IIterable<HSTRING> = vec![CONNECTED.clone(), CONTAINER.clone()].into();
    let w = DeviceInformation::CreateWatcherAqsFilterAndAdditionalProperties(&BluetoothDevice::GetDeviceSelectorFromPairingState(true)?, &props)?;
    let send = tx.clone();
    w.Added(&TypedEventHandler::<DeviceWatcher, DeviceInformation>::new(move |_, d| {
        if let Some(d) = d.as_ref() {
            let (on, container) = properties(&d.Properties()?);
            let _ = send.send(Cmd::Paired(d.Id()?.to_string(), Some(d.Name()?.to_string()), on, container));
        }
        Ok(())
    }))?;
    let send = tx.clone();
    w.Updated(&TypedEventHandler::<DeviceWatcher, DeviceInformationUpdate>::new(move |_, d| {
        if let Some(d) = d.as_ref() {
            let (on, container) = properties(&d.Properties()?);
            let _ = send.send(Cmd::Paired(d.Id()?.to_string(), None, on, container));
        }
        Ok(())
    }))?;
    let send = tx.clone();
    w.Removed(&TypedEventHandler::<DeviceWatcher, DeviceInformationUpdate>::new(move |_, d| {
        if let Some(d) = d.as_ref() {
            let _ = send.send(Cmd::Unpaired(d.Id()?.to_string()));
        }
        Ok(())
    }))?;
    let send = tx.clone();
    w.EnumerationCompleted(&TypedEventHandler::<DeviceWatcher, IInspectable>::new(move |_, _| {
        let _ = send.send(Cmd::Listed);
        Ok(())
    }))?;
    w.Start()?;
    Ok(w)
}

/// Ends with the value.
struct Ear(BluetoothLEAdvertisementWatcher);
impl Ear {
    fn open(tx: &Sender<Cmd>) -> Result<Ear> {
        let w = BluetoothLEAdvertisementWatcher::new()?;
        // The rest is sorted out before it gets here: phones and watches talk all the time.
        let data = windows::Storage::Streams::DataWriter::new()?;
        data.WriteBytes(&[APPLE as u8, 0, HEAD[0], HEAD[1]])?;
        w.AdvertisementFilter()?.BytePatterns()?.Append(&BluetoothLEAdvertisementBytePattern::Create(0xFF, 0, &data.DetachBuffer()?)?)?;
        w.SetScanningMode(BluetoothLEScanningMode::Passive)?;
        let send = tx.clone();
        w.Received(&TypedEventHandler::<BluetoothLEAdvertisementWatcher, BluetoothLEAdvertisementReceivedEventArgs>::new(move |_, a| {
            let Some(a) = a.as_ref() else { return Ok(()) };
            for m in a.Advertisement()?.ManufacturerData()? {
                let b = m.Data()?;
                let mut v = vec![0; b.Length()? as usize];
                DataReader::FromBuffer(&b)?.ReadBytes(&mut v)?;
                if let Some(h) = smooth_core::buds::read(&v).filter(|_| m.CompanyId() == Ok(APPLE)) {
                    let _ = send.send(Cmd::Heard(a.BluetoothAddress()?, a.RawSignalStrengthInDBm()?, h));
                }
            }
            Ok(())
        }))?;
        w.Start()?;
        Ok(Ear(w))
    }
}
impl Drop for Ear {
    fn drop(&mut self) {
        let _ = self.0.Stop();
    }
}

/// Model and level, as far as Windows knows them.
fn facts(container: u128) -> (Option<u16>, Option<u8>) {
    const MAKER: &HSTRING = h!("{2BD67D8B-8BEB-48D5-87E0-6CDA3428040A} 7");
    const MODEL: &HSTRING = h!("{2BD67D8B-8BEB-48D5-87E0-6CDA3428040A} 8");
    const BATTERY: &HSTRING = h!("{104EA319-6EE2-4701-BD47-8DDBF425BBE5} 2");
    let ask = || -> Result<(Option<u16>, Option<u8>)> {
        let props: windows_collections::IIterable<HSTRING> = vec![MAKER.clone(), MODEL.clone(), BATTERY.clone()].into();
        let of = HSTRING::from(format!("System.Devices.ContainerId:=\"{{{:?}}}\"", GUID::from_u128(container)));
        let (mut model, mut battery) = (None, None);
        for d in DeviceInformation::FindAllAsyncWithKindAqsFilterAndAdditionalProperties(&of, &props, DeviceInformationKind::Device)?.join()? {
            let p = d.Properties()?;
            let value = |k: &HSTRING| p.Lookup(k).ok()?.cast::<IPropertyValue>().ok();
            if value(MAKER).and_then(|v| v.GetUInt16().ok()) == Some(APPLE) {
                model = value(MODEL).and_then(|v| v.GetUInt16().ok()).or(model);
            }
            battery = value(BATTERY).and_then(|v| v.GetUInt8().ok()).or(battery);
        }
        Ok((model, battery.map(|b| b.min(100))))
    };
    ask().unwrap_or_default()
}

/// The ways sound can go to it, connected or not. Without any it is no pair of headphones.
fn outputs(container: u128) -> Result<Vec<IMMDevice>> {
    const OF: windows::Win32::Foundation::PROPERTYKEY = windows::Win32::Foundation::PROPERTYKEY { fmtid: GUID::from_u128(0x8c7ed206_3f8a_4827_b3ab_ae9e1faefc6c), pid: 2 };
    unsafe {
        let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let all = e.EnumAudioEndpoints(eRender, DEVICE_STATE(DEVICE_STATE_ACTIVE.0 | DEVICE_STATE_UNPLUGGED.0 | DEVICE_STATE_NOTPRESENT.0))?;
        let mut out = vec![];
        for i in 0..all.GetCount()? {
            let d = all.Item(i)?;
            let of = d.OpenPropertyStore(STGM_READ).and_then(|s| s.GetValue(&OF)).ok().and_then(|v| {
                let v = &v.Anonymous.Anonymous;
                (v.vt == windows::Win32::System::Variant::VT_CLSID && !v.Anonymous.puuid.is_null()).then(|| (*v.Anonymous.puuid).to_u128())
            });
            if of == Some(container) {
                out.push(d);
            }
        }
        Ok(out)
    }
}
pub fn is_headset(container: u128) -> bool {
    container != 0 && outputs(container).is_ok_and(|o| !o.is_empty())
}
/// What *Connect* in the sound settings of Windows does: ask the driver behind each output.
pub fn connect(container: u128, on: bool) -> Result<()> {
    const BLUETOOTH_AUDIO: GUID = GUID::from_u128(0x7fa06c40_b8f6_4c7e_8556_e8c33a12e54d);
    const GET: u32 = 1;
    let mut done = Err(windows::Win32::Foundation::E_FAIL.into());
    for d in outputs(container)? {
        let ask = || -> Result<()> {
            unsafe {
                let topology: IDeviceTopology = d.Activate(CLSCTX_ALL, None)?;
                let far = topology.GetConnector(0)?.GetConnectedTo()?.cast::<IPart>()?;
                let id = far.GetTopologyObject()?.GetDeviceId()?;
                let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
                let driver = e.GetDevice(id);
                CoTaskMemFree(Some(id.0 as _));
                let driver: IKsControl = driver?.Activate(CLSCTX_ALL, None)?;
                let p = KSIDENTIFIER { Anonymous: KSIDENTIFIER_0 { Anonymous: KSIDENTIFIER_0_0 { Set: BLUETOOTH_AUDIO, Id: !on as u32, Flags: GET } } };
                let mut n = 0;
                driver.KsProperty(&p, size_of::<KSIDENTIFIER>() as u32, std::ptr::null_mut(), 0, &mut n)
            }
        };
        // It has several, and not all of them take part.
        done = ask().or(done);
    }
    done
}

/// `post` hears first of all what is connected already, even if that is nothing. `away` hears of those that are not.
pub fn start(post: Post<Option<Headset>>, away: Post<Vec<Known>>) -> Sender<Cmd> {
    let (tx, rx) = channel();
    let own = tx.clone();
    crate::util::thread("headphones", move || {
        let Ok(_watcher) = watch(&own) else { return post(None) };
        let mut paired: Vec<Paired> = vec![];
        let mut now: Option<Headset> = None;
        let mut ear: Option<(Ear, Follow)> = None;
        let mut listed = false;
        // Finding out what something is takes a while, and does not change.
        let mut models: HashMap<u128, Option<u16>> = HashMap::new();
        let (mut used, mut told): (Vec<u128>, Vec<Known>) = (vec![], vec![]);
        while let Ok(c) = rx.recv() {
            let before = now.clone();
            let others = matches!(c, Cmd::Paired(..) | Cmd::Unpaired(_) | Cmd::Listed);
            match c {
                Cmd::Paired(id, name, on, container) => {
                    let i = paired.iter().position(|p| p.id == id).unwrap_or_else(|| {
                        paired.push(Paired { id, name: String::new(), on: false, container: 0 });
                        paired.len() - 1
                    });
                    let p = &mut paired[i];
                    p.name = name.unwrap_or(std::mem::take(&mut p.name));
                    p.container = container.unwrap_or(p.container);
                    let was = p.on;
                    p.on = on.unwrap_or(was);
                    let (container, on) = (p.container, p.on);
                    if on && !was && is_headset(container) {
                        // The last to come is the one in use.
                        let (model, battery) = facts(container);
                        now = Some(Headset { container, name: paired[i].name.clone(), model, battery, buds: None });
                    }
                }
                Cmd::Unpaired(id) => paired.retain(|p| p.id != id),
                Cmd::Listed => {
                    listed = true;
                    post(now.clone());
                }
                Cmd::Heard(address, loud, h) => {
                    if let (Some(n), Some((_, f))) = (&mut now, &mut ear) {
                        if let Some(b) = f.hear(address, loud, &h, crate::util::now()) {
                            n.buds = Some(b);
                        }
                    }
                }
                Cmd::Refresh => {
                    if let Some(n) = now.as_mut().filter(|n| n.model.is_none()) {
                        n.battery = facts(n.container).1.or(n.battery);
                    }
                }
                Cmd::Connect(container, on) => {
                    let _ = connect(container, on);
                }
            }
            if now.as_ref().is_some_and(|n| !paired.iter().any(|p| p.on && p.container == n.container)) {
                now = None;
            }
            let which = |h: &Option<Headset>| h.as_ref().map(|h| h.container);
            if which(&now) != which(&before) {
                ear = now.as_ref().and_then(|n| n.model).and_then(|m| Some((Ear::open(&own).ok()?, Follow::new(m))));
                if now.as_ref().is_some_and(|n| n.model.is_none()) {
                    // The others tell Windows, and take a moment for it.
                    let later = own.clone();
                    std::thread::spawn(move || {
                        std::thread::sleep(std::time::Duration::from_secs(4));
                        let _ = later.send(Cmd::Refresh);
                    });
                }
            }
            if listed && now != before {
                post(now.clone());
            }
            if let Some(n) = &now {
                used.retain(|u| *u != n.container);
                used.push(n.container);
            }
            if listed && others {
                let mut list = vec![];
                for p in paired.iter().filter(|p| !p.on && !paired.iter().any(|q| q.on && q.container == p.container)) {
                    if !models.contains_key(&p.container) && is_headset(p.container) {
                        models.insert(p.container, facts(p.container).0);
                    }
                    if let Some(model) = models.get(&p.container) {
                        list.push(Known { container: p.container, name: p.name.clone(), model: *model });
                    }
                }
                let list = order(list, &used);
                if list != told {
                    told.clone_from(&list);
                    away(list);
                }
            }
        }
    });
    tx
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_last_in_use_comes_first() {
        let k = |container, model| Known { container, name: String::new(), model };
        let all = vec![k(1, None), k(2, Some(0x2024)), k(3, None), k(2, Some(0x2024))];
        let ids = |used: &[u128]| order(all.clone(), used).iter().map(|k| k.container).collect::<Vec<_>>();
        assert_eq!(ids(&[]), [2, 1, 3]);
        assert_eq!(ids(&[1, 3]), [3, 1, 2]);
    }
}
