//! Windows' loopback: what goes to the speakers, as this program may hear it.

use std::{
    mem::ManuallyDrop,
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

use windows::{
    core::{implement, Interface, IUnknown, Ref, Result, HRESULT},
    Win32::{
        Foundation::E_FAIL,
        Media::Audio::{
            eConsole, eRender, ActivateAudioInterfaceAsync, IActivateAudioInterfaceAsyncOperation,
            IActivateAudioInterfaceCompletionHandler, IActivateAudioInterfaceCompletionHandler_Impl, IAudioCaptureClient, IAudioClient,
            IMMDeviceEnumerator, MMDeviceEnumerator, AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_SHAREMODE_SHARED,
            AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM, AUDCLNT_STREAMFLAGS_LOOPBACK, AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY,
            AUDIOCLIENT_ACTIVATION_PARAMS, AUDIOCLIENT_ACTIVATION_PARAMS_0, AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
            AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS, PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE,
            VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK, WAVEFORMATEX,
        },
        System::{
            Com::{
                CoCreateInstance, CoInitializeEx, StructuredStorage::PROPVARIANT, BLOB, CLSCTX_ALL, COINIT_MULTITHREADED,
            },
            Variant::VT_BLOB,
        },
    },
};

use crate::services::{media, processes};

pub const RATE: u32 = 48_000;
const CHANNELS: u16 = 2;
/// The format number for samples as floating point.
const FLOAT: u16 = 3;
/// How long the sound may wait in Windows' buffer, in 100 ns steps.
const BUFFER: i64 = 2_000_000;
/// How often the default speakers are checked for having changed.
const CHECK: Duration = Duration::from_secs(5);

/// Hands one channel of what `player` plays to `each`, until `stop` is set or
/// the speakers change.
pub fn listen(player: &str, stop: &AtomicBool, each: &mut dyn FnMut(&[f32])) -> Result<()> {
    // SAFETY: COM is set up on this thread first, and every interface is
    // made and used on this thread only.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        // The player's first program; Windows takes its children with it.
        let own = processes::roots(|exe| media::plays_for(player, exe)).first().and_then(|&pid| only(pid).and_then(|client| started(client)).ok());
        let client = match own {
            Some(client) => client,
            // An older Windows: everything the speakers get.
            None => started(everything()?)?,
        };
        let capture: IAudioCaptureClient = client.GetService()?;
        let device = default_device()?;
        let mut mono = Vec::new();
        let mut checked = Instant::now();
        while !stop.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(10));
            while capture.GetNextPacketSize()? > 0 {
                let (mut data, mut frames, mut flags) = (std::ptr::null_mut(), 0u32, 0u32);
                capture.GetBuffer(&mut data, &mut frames, &mut flags, None, None)?;
                mono.clear();
                if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || data.is_null() {
                    mono.resize(frames as usize, 0.0);
                } else {
                    // The format asked for: pairs of floats.
                    let samples = std::slice::from_raw_parts(data.cast::<f32>(), frames as usize * usize::from(CHANNELS));
                    mono.extend(samples.as_chunks::<2>().0.iter().map(|pair| (pair[0] + pair[1]) / 2.0));
                }
                capture.ReleaseBuffer(frames)?;
                each(&mono);
            }
            if checked.elapsed() > CHECK {
                checked = Instant::now();
                if default_device()? != device {
                    break;
                }
            }
        }
        let _ = client.Stop();
    }
    Ok(())
}

unsafe fn default_device() -> Result<String> {
    // SAFETY: the caller has set up COM; the id is freed after copying.
    unsafe {
        let enumerator: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let id = enumerator.GetDefaultAudioEndpoint(eRender, eConsole)?.GetId()?;
        let text = id.to_string().unwrap_or_default();
        windows::Win32::System::Com::CoTaskMemFree(Some(id.0.cast()));
        Ok(text)
    }
}

unsafe fn everything() -> Result<IAudioClient> {
    // SAFETY: the caller has set up COM.
    unsafe {
        let enumerator: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        enumerator.GetDefaultAudioEndpoint(eRender, eConsole)?.Activate(CLSCTX_ALL, None)
    }
}

/// Start `client` recording the speakers' side.
unsafe fn started(client: IAudioClient) -> Result<IAudioClient> {
    let block = CHANNELS * 4;
    let format = WAVEFORMATEX {
        wFormatTag: FLOAT,
        nChannels: CHANNELS,
        nSamplesPerSec: RATE,
        nAvgBytesPerSec: RATE * u32::from(block),
        nBlockAlign: block,
        wBitsPerSample: 32,
        cbSize: 0,
    };
    // SAFETY: a fresh client; the format outlives the call.
    unsafe {
        let flags = AUDCLNT_STREAMFLAGS_LOOPBACK | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
        client.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, BUFFER, 0, &format, None)?;
        client.Start()?;
    }
    Ok(client)
}

#[implement(IActivateAudioInterfaceCompletionHandler)]
struct Done(std::sync::mpsc::Sender<()>);

impl IActivateAudioInterfaceCompletionHandler_Impl for Done_Impl {
    fn ActivateCompleted(&self, _: Ref<IActivateAudioInterfaceAsyncOperation>) -> Result<()> {
        let _ = self.0.send(());
        Ok(())
    }
}

/// A client that hears one program and its children only (Windows 11, and
/// late builds of Windows 10).
unsafe fn only(pid: u32) -> Result<IAudioClient> {
    let mut params = AUDIOCLIENT_ACTIVATION_PARAMS {
        ActivationType: AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
        Anonymous: AUDIOCLIENT_ACTIVATION_PARAMS_0 {
            ProcessLoopbackParams: AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS {
                TargetProcessId: pid,
                ProcessLoopbackMode: PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE,
            },
        },
    };
    // The parameters go as a blob that points at them. It is never freed: it
    // owns nothing (`ManuallyDrop` keeps `PropVariantClear` off it).
    let mut blob = ManuallyDrop::new(PROPVARIANT::default());
    // SAFETY: the blob and `params` outlive the call that reads them, which
    // is waited for; the result is asked for once it is done.
    unsafe {
        let inner = &mut *blob.Anonymous.Anonymous;
        inner.vt = VT_BLOB;
        inner.Anonymous.blob = BLOB { cbSize: size_of::<AUDIOCLIENT_ACTIVATION_PARAMS>() as u32, pBlobData: (&raw mut params).cast() };
        let (done, wait) = std::sync::mpsc::channel();
        let handler: IActivateAudioInterfaceCompletionHandler = Done(done).into();
        let operation = ActivateAudioInterfaceAsync(VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK, &IAudioClient::IID, Some(&*blob), &handler)?;
        wait.recv_timeout(Duration::from_secs(2)).map_err(|_| windows::core::Error::from(E_FAIL))?;
        let (mut result, mut client) = (HRESULT(0), None::<IUnknown>);
        operation.GetActivateResult(&mut result, &mut client)?;
        result.ok()?;
        client.ok_or_else(|| windows::core::Error::from(E_FAIL))?.cast()
    }
}
