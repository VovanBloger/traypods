//! No unattended mode. Only the preview button requests a standard Windows UAC prompt.
//! The administrator must read the warning and opt in on the lab machine.
use super::{files, local, security, text, wide, Handle, System};
use crate::dialog_text;
use crate::handoff::{self, Review};
use crate::{
    engine::{self, Fault, Machine, Outcome, Res},
    receipt::{Phase, Step},
};
use alloc::vec::Vec;
use core::{
    ffi::c_void,
    num::NonZeroU128,
    ptr::{null, null_mut},
    sync::atomic::{AtomicU32, Ordering},
};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::*,
        Security::Cryptography::{BCryptGenRandom, BCRYPT_USE_SYSTEM_PREFERRED_RNG},
        System::{
            LibraryLoader::GetModuleFileNameW,
            Threading::{CreateThread, WaitForSingleObject},
        },
        UI::{Controls::*, WindowsAndMessaging::*},
    },
};

const CONFIRM: i32 = 101;
const DONE: u32 = 99;
static STAGE: AtomicU32 = AtomicU32::new(0);
pub fn stage(step: Step, undo: bool, shared: Option<crate::receipt::Shared>) {
    if let Some(x) = shared {
        if matches!(step, Step::Filter | Step::Controller | Step::Root) {
            let msg = match (x.upgrade, undo) {
                (true, false) => 15,
                (true, true) => 16,
                (false, false) => 17,
                (false, true) => 18,
            };
            STAGE.store(msg, Ordering::Release);
            return;
        }
    }
    STAGE.store(
        1 + step as u32 + if undo { 7 } else { 0 },
        Ordering::Release,
    );
}
fn message(n: u32) -> &'static str {
    match n {
        15 => tr!(UpgradeProgress),
        16 => tr!(RestoreProgress),
        17 => tr!(CheckController),
        18 => tr!(KeepUsb),
        1 => tr!(CheckFiles),
        2 => tr!(AddFilter),
        3 => tr!(AddController),
        4 => tr!(WaitController),
        5 => tr!(AddService),
        6 => tr!(SaveProfile),
        7 => tr!(CheckService),
        8 => tr!(CleanFiles),
        9 => tr!(ReleaseFilter),
        10 => tr!(ReleaseController),
        11 => tr!(DisableController),
        12 => tr!(RemoveService),
        13 => tr!(ClearProfile),
        14 => tr!(WaitBluetooth),
        _ => tr!(CheckPc),
    }
}
unsafe extern "system" fn tick(hwnd: HWND, msg: u32, _: WPARAM, _: LPARAM, state: isize) -> i32 {
    let now = STAGE.load(Ordering::Acquire);
    match msg as i32 {
        TDN_CREATED => unsafe {
            SendMessageW(hwnd, TDM_ENABLE_BUTTON as u32, IDOK as usize, 0);
            SendMessageW(hwnd, TDM_SET_PROGRESS_BAR_MARQUEE as u32, 1, 35);
        },
        TDN_TIMER if now == DONE => unsafe {
            SendMessageW(hwnd, TDM_ENABLE_BUTTON as u32, IDOK as usize, 1);
            SendMessageW(hwnd, TDM_CLICK_BUTTON as u32, IDOK as usize, 0);
        },
        TDN_TIMER => unsafe {
            // The synchronous dialog owns this stack slot until it returns.
            let last = state as *mut u32;
            if last.read() != now {
                last.write(now);
                SendMessageW(
                    hwnd,
                    TDM_SET_ELEMENT_TEXT as u32,
                    TDE_CONTENT as usize,
                    wide(message(now)).as_ptr() as isize,
                );
            }
        },
        TDN_BUTTON_CLICKED if now != DONE => return 1,
        _ => (),
    }
    0
}
unsafe extern "system" fn progress(_: *mut c_void) -> u32 {
    let mut last = 0u32;
    let head = wide(tr!(Wait));
    let status = wide(message(0));
    let title = wide(tr!(WizardTitle));
    let cfg = TASKDIALOGCONFIG {
        cbSize: size_of::<TASKDIALOGCONFIG>() as u32,
        dwFlags: TDF_CALLBACK_TIMER | TDF_SHOW_MARQUEE_PROGRESS_BAR,
        dwCommonButtons: TDCBF_OK_BUTTON,
        pszWindowTitle: title.as_ptr(),
        cxWidth: 260,
        pszMainInstruction: head.as_ptr(),
        pszContent: status.as_ptr(),
        pfCallback: Some(tick),
        lpCallbackData: core::ptr::addr_of_mut!(last) as isize,
        ..Default::default()
    };
    unsafe {
        TaskDialogIndirect(&cfg, null_mut(), null_mut(), null_mut());
    }
    0
}
fn execute(task: impl FnOnce() -> Res<Outcome>) -> Res<Outcome> {
    // This thread only displays progress. The installer thread remains
    // the sole writer and cannot be aborted from the progress dialog.
    let ui =
        Handle::new(unsafe { CreateThread(null(), 0, Some(progress), null(), 0, null_mut()) })?;
    let result = task();
    STAGE.store(DONE, Ordering::Release);
    unsafe {
        WaitForSingleObject(ui.0, 3000);
    }
    result
}
unsafe extern "system" fn confirm_tick(
    hwnd: HWND,
    msg: u32,
    checked: WPARAM,
    _: LPARAM,
    _: isize,
) -> i32 {
    let msg = msg as i32;
    if msg == TDN_CREATED || msg == TDN_VERIFICATION_CLICKED {
        let allow = msg == TDN_VERIFICATION_CLICKED && checked != 0;
        unsafe {
            SendMessageW(
                hwnd,
                TDM_ENABLE_BUTTON as u32,
                CONFIRM as usize,
                allow as isize,
            );
        }
    }
    0
}
// Keep all three buffers alive until the synchronous native dialog closes.
// With no extra information Windows omits the expander altogether.
struct Details {
    text: Vec<u16>,
    show: Vec<u16>,
    hide: Vec<u16>,
}
impl Details {
    fn new(text: &str) -> Self {
        Self {
            text: wide(text),
            show: wide(tr!(ShowDetails)),
            hide: wide(tr!(HideDetails)),
        }
    }
    fn config(&self) -> TASKDIALOGCONFIG {
        if self.text.len() <= 1 {
            return TASKDIALOGCONFIG::default();
        }
        TASKDIALOGCONFIG {
            pszExpandedInformation: self.text.as_ptr(),
            pszCollapsedControlText: self.show.as_ptr(),
            pszExpandedControlText: self.hide.as_ptr(),
            ..Default::default()
        }
    }
}

enum Prompt {
    Review,
    Confirm,
}
impl Prompt {
    fn ask(self, title: &str, body: &str, action: &str, more: &str) -> Res<bool> {
        let head = wide(title);
        let body = wide(body);
        let label = wide(action);
        let consent = wide(tr!(Consent));
        let button = TASKDIALOG_BUTTON {
            nButtonID: CONFIRM,
            pszButtonText: label.as_ptr(),
        };
        let title = wide(tr!(WizardTitle));
        let details = Details::new(more);
        let mut cfg = TASKDIALOGCONFIG {
            cbSize: size_of::<TASKDIALOGCONFIG>() as u32,
            pszWindowTitle: title.as_ptr(),
            dwFlags: TDF_ALLOW_DIALOG_CANCELLATION | TDF_USE_COMMAND_LINKS,
            dwCommonButtons: TDCBF_CANCEL_BUTTON,
            nDefaultButton: IDCANCEL,
            pszMainInstruction: head.as_ptr(),
            pszContent: body.as_ptr(),
            cButtons: 1,
            pButtons: &button,
            cxWidth: 276,
            ..details.config()
        };
        match self {
            Self::Review => cfg.pfCallback = Some(shield),
            Self::Confirm => {
                cfg.Anonymous1.pszMainIcon = TD_WARNING_ICON;
                cfg.pszVerificationText = consent.as_ptr();
                cfg.pfCallback = Some(confirm_tick);
            }
        }
        let (mut choice, mut accept) = (0, 0);
        if unsafe { TaskDialogIndirect(&cfg, &mut choice, null_mut(), &mut accept) } < 0 {
            return Err(Fault::Permission);
        }
        Ok(choice == CONFIRM && (matches!(self, Self::Review) || accept == 1))
    }
}
fn info(title: &str, body: &str, warning: bool, more: &str) {
    let details = Details::new(more);
    let head = wide(title);
    let detail = wide(body);
    let title = wide(tr!(WizardTitle));
    let cfg = TASKDIALOGCONFIG {
        cbSize: size_of::<TASKDIALOGCONFIG>() as u32,
        pszWindowTitle: title.as_ptr(),
        dwFlags: TDF_ALLOW_DIALOG_CANCELLATION,
        dwCommonButtons: TDCBF_CLOSE_BUTTON,
        Anonymous1: TASKDIALOGCONFIG_0 {
            pszMainIcon: if warning {
                TD_WARNING_ICON
            } else {
                TD_INFORMATION_ICON
            },
        },
        pszMainInstruction: head.as_ptr(),
        pszContent: detail.as_ptr(),
        cxWidth: 270,
        ..details.config()
    };
    unsafe {
        TaskDialogIndirect(&cfg, null_mut(), null_mut(), null_mut());
    }
}
fn executable() -> Res<alloc::string::String> {
    let mut buf = [0u16; 260];
    let n = unsafe { GetModuleFileNameW(null_mut(), buf.as_mut_ptr(), buf.len() as u32) };
    if n == 0 || n as usize >= buf.len() {
        return Err(Fault::Plan);
    }
    let exe = text(&buf)?;
    if !local(&exe) || !exe.to_ascii_lowercase().ends_with(".exe") {
        return Err(Fault::Plan);
    }
    use windows_sys::Win32::Storage::FileSystem::*;
    for path in exe
        .match_indices('\\')
        .skip(1)
        .map(|(i, _)| &exe[..i])
        .chain(core::iter::once(exe.as_str()))
    {
        let attrs = unsafe { GetFileAttributesW(wide(path).as_ptr()) };
        if attrs == INVALID_FILE_ATTRIBUTES || attrs & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return Err(Fault::Files);
        }
    }
    Ok(exe)
}
fn plan() -> Res<Option<Vec<u8>>> {
    let exe = executable()?;
    let parent = exe.rsplit_once('\\').ok_or(Fault::Plan)?.0;
    files::read(&format!(r"{parent}\TrayPods-Aap.plan"), 4096, false)
}
fn fresh() -> Res<NonZeroU128> {
    let mut id = [0u8; 16];
    if unsafe {
        BCryptGenRandom(
            null_mut(),
            id.as_mut_ptr(),
            16,
            BCRYPT_USE_SYSTEM_PREFERRED_RNG,
        )
    } != 0
    {
        return Err(Fault::Service);
    }
    NonZeroU128::new(u128::from_le_bytes(id)).ok_or(Fault::Service)
}

use traypods_aap_service::preparation::{Choice, Inventory};

fn discover() -> Res<Inventory> {
    traypods_aap_service::discover(&security::operator()?).map_err(|_| Fault::Inventory)
}
fn pick(list: &Inventory) -> Res<Option<&Choice>> {
    let rows = list.choices();
    if rows.is_empty() {
        return Err(Fault::NoPair);
    }
    let raw: Vec<_> = rows.iter().map(Choice::label).collect();
    let (names, more) = dialog_text::choices(&raw).ok_or(Fault::Conflict)?;
    let details = Details::new(&more);
    let labels: Vec<_> = names.iter().map(|name| wide(name)).collect();
    let buttons: Vec<_> = labels
        .iter()
        .enumerate()
        .map(|(i, s)| TASKDIALOG_BUTTON {
            nButtonID: 200 + i as i32,
            pszButtonText: s.as_ptr(),
        })
        .collect();
    let title = wide(tr!(WizardTitle));
    let head = wide(tr!(PickTitle));
    let body = wide(tr!(PickBody));
    let cfg = TASKDIALOGCONFIG {
        cbSize: size_of::<TASKDIALOGCONFIG>() as u32,
        pszWindowTitle: title.as_ptr(),
        dwFlags: TDF_ALLOW_DIALOG_CANCELLATION | TDF_USE_COMMAND_LINKS,
        dwCommonButtons: TDCBF_CANCEL_BUTTON,
        nDefaultButton: IDCANCEL,
        pszMainInstruction: head.as_ptr(),
        pszContent: body.as_ptr(),
        cButtons: buttons.len() as u32,
        pButtons: buttons.as_ptr(),
        cxWidth: 276,
        ..details.config()
    };
    let mut button = 0;
    if unsafe { TaskDialogIndirect(&cfg, &mut button, null_mut(), null_mut()) } < 0 {
        return Err(Fault::Permission);
    }
    if button == IDCANCEL {
        return Ok(None);
    }
    let i = button
        .checked_sub(200)
        .and_then(|n| usize::try_from(n).ok());
    list.selected(i).map(Some).ok_or(Fault::Conflict)
}
unsafe extern "system" fn shield(hwnd: HWND, msg: u32, _: WPARAM, _: LPARAM, _: isize) -> i32 {
    if msg as i32 == TDN_CREATED {
        unsafe {
            SendMessageW(
                hwnd,
                TDM_SET_BUTTON_ELEVATION_REQUIRED_STATE as u32,
                CONFIRM as usize,
                1,
            );
        }
    }
    0
}

fn offer_install(body: &str, details: &str, retry: bool) -> Res<bool> {
    let title = if retry { tr!(Cancelled) } else { tr!(Checked) };
    Prompt::Review.ask(title, body, tr!(Continue), details)
}

fn elevate(arg: &str) -> Res<bool> {
    use windows_sys::Win32::{System::Com::*, UI::Shell::*};
    // Only this local EXE, a compiled locale code and the optional review digest.
    // Do not inherit an arbitrary working directory or dispatch an external tool.
    let exe = executable()?;
    let directory = wide(&exe[..=exe.rfind('\\').ok_or(Fault::Files)?]);
    let image = wide(&exe);
    let params = wide(&crate::i18n::for_elevation(arg)?);
    let mut shell = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
        lpVerb: w!("runas"),
        lpFile: image.as_ptr(),
        lpParameters: params.as_ptr(),
        lpDirectory: directory.as_ptr(),
        nShow: SW_SHOWNORMAL,
        ..Default::default()
    };
    unsafe {
        let hr = CoInitializeEx(
            null(),
            (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) as u32,
        );
        if hr < 0 {
            return Err(Fault::Elevation);
        }
        let ok = ShellExecuteExW(&mut shell);
        let error = GetLastError();
        CoUninitialize();
        if ok != 0 {
            Ok(true)
        } else if error == ERROR_CANCELLED {
            Ok(false)
        } else {
            Err(Fault::Elevation)
        }
    }
}

fn inspect() -> Res<Option<Outcome>> {
    // Recovery goes through the elevated journal path. Never describe our
    // own active installation as third-party software.
    let dir = wide(&super::root()?);
    let present =
        unsafe { windows_sys::Win32::Storage::FileSystem::GetFileAttributesW(dir.as_ptr()) }
            != u32::MAX;
    if present || super::scm::tray_present()? {
        if Prompt::Review.ask(
            tr!(MaintenanceTitle),
            tr!(MaintenanceBody),
            tr!(Inspect),
            "",
        )? {
            elevate("")?;
        }
        return Ok(None);
    }
    let shared = super::scm::shared_pair()?;
    if !super::supported() {
        return Err(Fault::Unsupported);
    }
    let inventory;
    let (data, selected, source) = if let Some(file) = plan()? {
        (file, None, alloc::string::String::from(tr!(PlanSource)))
    } else {
        inventory = discover()?;
        let Some(row) = pick(&inventory)? else {
            return Ok(None);
        };
        let refreshed = discover()?.refresh(row).map_err(|_| Fault::Conflict)?;
        (
            refreshed,
            Some(row),
            alloc::string::String::from(row.label().lines().next().ok_or(Fault::Plan)?),
        )
    };
    let profile = engine::enroll(&data)?;
    if profile.sid() != security::operator()? {
        return Err(Fault::Permission);
    }
    profile
        .check_staged_pair()
        .map_err(|_| Fault::Unsupported)?;
    let (instance, from, to) = profile.adapter();
    let adapter = format!("{instance}\n{from} → {to}");
    let (body, details) = dialog_text::review(&source, &adapter, shared);
    handoff::offer(
        Review::new(&data, selected)?,
        |retry| offer_install(&body, &details, retry),
        elevate,
    )?;
    Ok(None)
}

fn resume_plan(r: &crate::receipt::Receipt) -> Res<Vec<u8>> {
    if let Some(file) = plan()? {
        return (crate::digest::sha(&file) == Some(r.plan))
            .then_some(file)
            .ok_or(Fault::Conflict);
    }
    let inventory = discover()?;
    let mut rows = inventory
        .choices()
        .iter()
        .filter(|row| crate::digest::sha(&row.plan()) == Some(r.plan));
    let row = rows.next().ok_or(Fault::NoPair)?;
    if rows.next().is_some() {
        return Err(Fault::Conflict);
    }
    Ok(row.plan())
}
fn request(arg: Option<&[u8]>) -> Res<Option<Outcome>> {
    let admin = security::admin();
    let review = handoff::route(arg, admin)?;
    if !admin {
        return inspect();
    }
    let _guard = security::lock()?;
    let mut sys = System(files::Home::open()?, None);
    if let Some(r) = sys.read()? {
        handoff::existing(review)?;
        if r.phase == Phase::AwaitingUsb {
            let data = resume_plan(&r);
            if let Ok(ref bytes) = data {
                let e = engine::enroll(bytes)?;
                let (instance, from, to) = e.adapter();
                let details = format!("{}\n\n{instance}\n{from} → {to}", tr!(ResumeDetails));
                if Prompt::Confirm.ask(
                    tr!(ResumeTitle),
                    tr!(ResumeBody),
                    tr!(ResumeAction),
                    &details,
                )? {
                    return execute(|| {
                        let current = resume_plan(&r)?;
                        if &current != bytes {
                            return Err(Fault::Conflict);
                        }
                        engine::resume(&mut sys, r, &current)
                    })
                    .map(Some);
                }
            } else {
                info(tr!(SelectionMissing), tr!(Reconnect), true, "");
            }
        }
        let (head, action) = if r.phase == Phase::Ready {
            (tr!(RemoveTitle), tr!(RemoveAction))
        } else {
            (tr!(Interrupted), tr!(RecoverAction))
        };
        if r.shared.is_some_and(|x| x.upgrade)
            && !Prompt::Confirm.ask(
                tr!(RestoreUsbTitle),
                tr!(RestoreUsbBody),
                tr!(RestoreUsbAction),
                "",
            )?
        {
            return Ok(None);
        }
        if !Prompt::Confirm.ask(head, tr!(RecoveryBody), action, tr!(RecoveryDetails))? {
            return Ok(None);
        }
        return execute(|| {
            if sys.read()? != Some(r) {
                return Err(Fault::Journal);
            }
            engine::remove(&mut sys)
        })
        .map(Some);
    }
    if !super::supported() {
        return Err(Fault::Unsupported);
    }
    sys.1 = super::controller::detect()?;
    let manual = plan()?;
    let inventory;
    let (data, chosen, source) = if let Some(data) = manual {
        if let Some(key) = review {
            key.require_manual(&data)?;
        }
        (data, None, alloc::string::String::from(tr!(PlanSource)))
    } else {
        inventory = discover()?;
        let row = match review {
            Some(key) => key.find(&inventory)?,
            None => match pick(&inventory)? {
                Some(row) => row,
                None => return Ok(None),
            },
        };
        let label = row.label();
        (
            row.plan(),
            Some(row),
            alloc::string::String::from(label.lines().next().ok_or(Fault::Plan)?),
        )
    };
    let body = engine::preview(&sys, &data)?;
    let usage = match sys.1 {
        Some(x) if x.upgrade => {
            if !Prompt::Confirm.ask(
                tr!(UpgradeTitle),
                tr!(UpgradeBody),
                tr!(UpgradeAction),
                tr!(UpgradeDetails),
            )? {
                return Ok(None);
            }
            tr!(UpgradeSummary)
        }
        Some(_) => tr!(ReuseSummary),
        None => tr!(InstallSummary),
    };
    let (risk, details) = dialog_text::install(&source, &body, usage);
    if !Prompt::Confirm.ask(tr!(ConfirmTitle), &risk, tr!(ConfirmAction), &details)? {
        return Ok(None);
    }
    execute(|| {
        // Never reinterpret a stale row number, a changed operator or a new
        // manual profile as the choice the operator confirmed.
        let current = match (chosen, plan()?) {
            (None, Some(file)) => file,
            (Some(row), None) => discover()?.refresh(row).map_err(|_| Fault::Conflict)?,
            _ => return Err(Fault::Conflict),
        };
        engine::confirmed(&mut sys, &data, &current, fresh()?)
    })
    .map(Some)
}
fn diagnostics(err: Fault) -> &'static str {
    match err {
        Fault::ExternalUsbip => tr!(UsbipRequirements),
        Fault::NoPair => tr!(AdapterRequirements),
        Fault::Inventory => tr!(InventoryDetails),
        Fault::Plan => tr!(PlanDetails),
        Fault::Unsupported => tr!(WindowsRequirements),
        Fault::Driver => tr!(DriverDetails),
        _ => "",
    }
}
fn describe(err: Fault) -> &'static str {
    match err {
        Fault::Elevation => tr!(ErrorElevation),
        Fault::ExistingInstall => tr!(ErrorExistingInstall),
        Fault::ExternalUsbip => tr!(ErrorExternalUsbip),
        Fault::NoPair => tr!(ErrorNoPair),
        Fault::Inventory => tr!(ErrorInventory),
        Fault::Permission => tr!(ErrorPermission),
        Fault::Plan => tr!(ErrorPlan),
        Fault::Trust => tr!(ErrorTrust),
        Fault::Unsupported => tr!(ErrorUnsupported),
        Fault::Conflict => tr!(ErrorConflict),
        Fault::Journal => tr!(ErrorJournal),
        Fault::Files => tr!(ErrorFiles),
        Fault::Driver => tr!(ErrorDriver),
        Fault::Device => tr!(ErrorDevice),
        Fault::Service => tr!(ErrorService),
        Fault::Start => tr!(ErrorStart),
        Fault::Busy => tr!(ErrorBusy),
        Fault::UnknownOwner => tr!(ErrorUnknownOwner),
        Fault::ReturnPending => tr!(ErrorReturnPending),
        Fault::Reboot => tr!(ErrorReboot),
    }
}
pub fn run(arg: Option<&[u8]>) -> i32 {
    let (title, body, code, more) = match crate::i18n::select(arg).and_then(request) {
        Ok(None) => return 0,
        Ok(Some(Outcome::Installed | Outcome::Unchanged)) => (tr!(Started), tr!(TestAudio), 0, ""),
        Ok(Some(Outcome::Removed | Outcome::Recovered | Outcome::Absent)) => {
            (tr!(Removed), tr!(VerifyOriginal), 0, "")
        }
        Ok(Some(Outcome::RolledBack(e))) => (tr!(RolledBack), describe(e), 3, diagnostics(e)),
        Ok(Some(Outcome::Pending(Fault::Reboot))) => (tr!(Reboot), describe(Fault::Reboot), 4, ""),
        Ok(Some(Outcome::Pending(e))) => (tr!(Paused), describe(e), 4, diagnostics(e)),
        Err(e) => (tr!(Failed), describe(e), 5, diagnostics(e)),
    };
    info(title, body, code != 0, more);
    code
}
