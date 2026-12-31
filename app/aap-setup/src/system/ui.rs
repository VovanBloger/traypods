//! No unattended mode. Only the preview button requests a standard Windows UAC prompt.
//! The administrator must read the warning and opt in on the lab machine.
use super::{files, local, security, text, wide, Handle, System};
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
    core::{w, PCWSTR},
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

const TITLE: PCWSTR = w!("TrayPods  ·  AirPods   /   Лаборатория");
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
fn message(n: u32) -> PCWSTR {
    match n {
        15 => w!("Обновляю общий USBip до 0.9.8.1"),
        16 => w!("Возвращаю исходный USBip 0.9.7.4"),
        17 => w!("Проверяю установленный контроллер USBip"),
        18 => w!("Сохраняю общий USBip без изменений"),
        1 => w!("Проверяю файлы и подписи usbip-win2"),
        2 => w!("Добавляю подписанный пакет фильтра USB"),
        3 => w!("Добавляю драйвер виртуального контроллера"),
        4 => w!("Жду готовности виртуального контроллера"),
        5 => w!("Регистрирую службу TrayPods"),
        6 => w!("Сохраняю локальный профиль"),
        7 => w!("Проверяю запуск службы и виртуального Bluetooth"),
        8 => w!("Завершаю очистку файлов"),
        9 => w!("Проверяю освобождение фильтра USB"),
        10 => w!("Проверяю освобождение пакета контроллера"),
        11 => w!("Отключаю виртуальный контроллер"),
        12 => w!("Удаляю службу TrayPods"),
        13 => w!("Проверяю журнал и удаляю локальный профиль"),
        14 => w!("Жду возврата исходного драйвера Bluetooth"),
        _ => w!("Проверяю готовность стенда"),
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
                    message(now) as isize,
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
    let cfg = TASKDIALOGCONFIG {
        cbSize: size_of::<TASKDIALOGCONFIG>() as u32,
        dwFlags: TDF_CALLBACK_TIMER | TDF_SHOW_MARQUEE_PROGRESS_BAR,
        dwCommonButtons: TDCBF_OK_BUTTON,
        pszWindowTitle: TITLE,
        cxWidth: 260,
        pszMainInstruction: w!("Дождись завершения операции"),
        pszContent: message(0),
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
fn confirm(title: &str, detail: &str, action: &str) -> Res<bool> {
    let head = wide(title);
    let body = wide(detail);
    let label = wide(action);
    let button = TASKDIALOG_BUTTON {
        nButtonID: CONFIRM,
        pszButtonText: label.as_ptr(),
    };
    let cfg = TASKDIALOGCONFIG {
        cbSize: size_of::<TASKDIALOGCONFIG>() as u32,
        pszWindowTitle: TITLE,
        dwFlags: TDF_ALLOW_DIALOG_CANCELLATION | TDF_USE_COMMAND_LINKS,
        Anonymous1: TASKDIALOGCONFIG_0 {
            pszMainIcon: TD_WARNING_ICON,
        },
        dwCommonButtons: TDCBF_CANCEL_BUTTON,
        nDefaultButton: IDCANCEL,
        pszMainInstruction: head.as_ptr(),
        pszContent: body.as_ptr(),
        pszVerificationText: w!("Я сохранил работу и готов к отключению USB и Bluetooth."),
        cButtons: 1,
        pButtons: &button,
        cxWidth: 276,
        pfCallback: Some(confirm_tick),
        ..Default::default()
    };
    let (mut choice, mut accept) = (0, 0);
    if unsafe { TaskDialogIndirect(&cfg, &mut choice, null_mut(), &mut accept) } < 0 {
        return Err(Fault::Permission);
    }
    Ok(choice == CONFIRM && accept == 1)
}
fn info(title: &str, body: &str, warning: bool) {
    let head = wide(title);
    let detail = wide(body);
    let cfg = TASKDIALOGCONFIG {
        cbSize: size_of::<TASKDIALOGCONFIG>() as u32,
        pszWindowTitle: TITLE,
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
        ..Default::default()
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
    let labels: Vec<_> = rows.iter().map(|c| wide(&c.label())).collect();
    let buttons: Vec<_> = labels
        .iter()
        .enumerate()
        .map(|(i, s)| TASKDIALOG_BUTTON {
            nButtonID: 200 + i as i32,
            pszButtonText: s.as_ptr(),
        })
        .collect();
    let cfg=TASKDIALOGCONFIG{
        cbSize:size_of::<TASKDIALOGCONFIG>() as u32,
        pszWindowTitle:TITLE,
        dwFlags:TDF_ALLOW_DIALOG_CANCELLATION|TDF_USE_COMMAND_LINKS,
        dwCommonButtons:TDCBF_CANCEL_BUTTON,
        nDefaultButton:IDCANCEL,
        pszMainInstruction:w!("Выбери AirPods и их адаптер"),
        pszContent:w!("Показаны стереоустройства Windows. Сверь последние четыре знака адреса наушников и USB-адаптер. Выбор запускает только проверку."),
        cButtons:buttons.len() as u32,pButtons:buttons.as_ptr(),cxWidth:310,
        ..Default::default()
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

fn offer_install(details: &str, retry: bool) -> Res<bool> {
    let body = wide(details);
    let button = TASKDIALOG_BUTTON {
        nButtonID: CONFIRM,
        pszButtonText: w!("Установить"),
    };
    let cfg = TASKDIALOGCONFIG {
        cbSize: size_of::<TASKDIALOGCONFIG>() as u32,
        pszWindowTitle: TITLE,
        dwFlags: TDF_ALLOW_DIALOG_CANCELLATION | TDF_USE_COMMAND_LINKS,
        dwCommonButtons: TDCBF_CANCEL_BUTTON,
        nDefaultButton: IDCANCEL,
        pszMainInstruction: if retry {
            w!("Запрос отменён. Выбор сохранён.")
        } else {
            w!("Адаптер проверен")
        },
        pszContent: body.as_ptr(),
        cButtons: 1,
        pButtons: &button,
        cxWidth: 306,
        pfCallback: Some(shield),
        ..Default::default()
    };
    let mut button_id = 0;
    if unsafe { TaskDialogIndirect(&cfg, &mut button_id, null_mut(), null_mut()) } < 0 {
        return Err(Fault::Permission);
    }
    Ok(button_id == CONFIRM)
}

fn elevate(arg: &str) -> Res<bool> {
    use windows_sys::Win32::{System::Com::*, UI::Shell::*};
    // Only this running local EXE and a bounded ASCII review digest.
    // Do not inherit an arbitrary working directory or dispatch an external tool.
    let exe = executable()?;
    let directory = wide(&exe[..=exe.rfind('\\').ok_or(Fault::Files)?]);
    let image = wide(&exe);
    let params = wide(arg);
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
        if confirm("Открыть мастер обслуживания AirPods?", "Мастер проверит журнал установки и предложит доступные действия. Для проверки нужны права администратора.", "Проверить установку")? {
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
        (
            file,
            None,
            alloc::string::String::from("Профиль TrayPods-Aap.plan"),
        )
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
    let external = if shared {
        "Уже установлен USBip. Мастер проверит его версию. Обновление требует отдельного согласия."
    } else {
        ""
    };
    let details=format!("{external}\n{source}\n{instance}\n{from} → {to}\n\nWindows запросит права администратора. Затем мастер ещё раз проверит выбор и попросит подтвердить смену драйвера. Bluetooth может временно отключиться.");
    handoff::offer(
        Review::new(&data, selected)?,
        |retry| offer_install(&details, retry),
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
                let details=format!("{instance}\n{from} → {to}\n\nМастер проверит установленный USBip 0.9.8.1 и исходные файлы. Служба переключит этот адаптер на WinUSB. Bluetooth временно отключится. Отмена откроет отдельное предложение отката.");
                if confirm(
                    "Продолжить установку после перезагрузки?",
                    &details,
                    "Проверить USBip и установить службу",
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
                info("Выбранные AirPods или адаптер недоступны","Для продолжения подключи те же наушники и открой мастер снова. Дальше можно только вернуть исходные драйверы.",true);
            }
        }
        let (head, action) = if r.phase == Phase::Ready {
            (
                "Удалить модуль AirPods с этого стенда?",
                "Вернуть исходный драйвер и удалить модуль",
            )
        } else {
            (
                "Предыдущая операция прервалась",
                "Продолжить возврат исходных настроек",
            )
        };
        if r.shared.is_some_and(|x|x.upgrade) && !confirm("Вернуть USBip 0.9.7.4 вместе с откатом модуля?", "Убедись, что другие программы сейчас не используют USBip. При возврате прежних драйверов возможна пауза в работе USB.", "Продолжить возврат")?{return Ok(None)}
        if !confirm(head,"Bluetooth может временно отключиться. Подключи проводную клавиатуру и мышь. Если драйвер занят или возврат не закончен, служба и нужные файлы останутся на диске.",action)?{
            return Ok(None)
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
        (
            data,
            None,
            alloc::string::String::from("Локальный профиль TrayPods-Aap.plan"),
        )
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
            if !confirm("Для управления AirPods нужно обновить USBip с 0.9.7.4 до 0.9.8.1", "Останови другие программы USBip и отключи виртуальные устройства. Будут обновлены драйвер контроллера и фильтр. USB-устройства могут временно отключиться. Прежние пакеты сохранятся для отката при сбое или удалении модуля. Возможна перезагрузка.", "Разрешить обновление при установке")?{return Ok(None)}
            "Обновить общий USBip до 0.9.8.1"
        }
        Some(_) => "Использовать установленный USBip 0.9.8.1. Его драйверы останутся на месте.",
        None => "Установить USBip 0.9.8.1 и создать виртуальный USB-контроллер",
    };
    let risk=format!("{usage}\n{source}\n{body}\n\nСлужба с автозапуском переведёт адаптер на WinUSB. При смене класса могут сброситься настройки драйвера. Это коснётся всех устройств этого Bluetooth-адаптера. Фильтр usbip-win2 может затронуть и другие концентраторы USB 3.0.\n\nСохрани работу и проверь резервную копию. Подключи проводную клавиатуру и мышь.");
    if !confirm(
        "Проверка адаптера пройдена. Установить модуль AirPods?",
        &risk,
        "Установить на выбранный адаптер",
    )? {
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
fn describe(err: Fault) -> &'static str {
    match err{
        Fault::Elevation=>"Windows не удалось открыть мастер с правами администратора. Установка не началась. Проверь доступность локального EXE и разрешение на запуск.",
        Fault::ExistingInstall=>"Служба TrayPodsAap уже зарегистрирована. Для проверки журнала, восстановления или удаления запусти этот же мастер от имени администратора.",
        Fault::ExternalUsbip=>"Не удалось подтвердить совместимость установленного USBip. Допускается целая пара драйверов 0.9.8.1 или обновление проверенной 0.9.7.4. Не удаляй их вручную. Если восстанавливаешь прерванную установку TrayPods, запусти этот же мастер от имени администратора.",
        Fault::NoPair=>"Подходящей пары нет. Подключи AirPods для стереозвука на стенде. Нужен отдельный USB-адаптер на корневом концентраторе. Если Windows скрывает данные, выбор недоступен.",
        Fault::Inventory=>"Не удалось однозначно определить пары или версию системного WinUSB. Проверь список устройств на стенде. При совпадении идентификаторов выбор заблокирован.",
        Fault::Permission=>"Требуются права администратора стенда и профиль этого пользователя. Модуль экспериментальный.",
        Fault::Plan=>"Не удалось проверить локальный профиль. Если рядом есть TrayPods-Aap.plan, проверь его по PROVISIONING.md. При ошибке автоматическая замена запрещена.",
        Fault::Trust=>"Проверка файлов или подписей драйверов не пройдена. Не отключай защиту Windows.",
        Fault::Unsupported=>"Требуется Windows x64 от сборки 18362. Проверь адаптер и исходный драйвер. Указанный в профиле вариант WinUSB должен пройти проверку подписи и версии. Это может быть системный winusb.inf или подготовленный пакет производителя.",
        Fault::Conflict=>"Выбор не совпал или компонент занят. Проверь наушники, адаптер, профиль и учётную запись Windows.",
        Fault::Journal=>"Не удалось подтвердить журнал этой версии. Сохрани файлы и используй исходный установщик.",
        Fault::Files=>"Проверь доступ к файлам модуля и свободное место.",
        Fault::Driver=>"Windows не подтвердила пакет драйвера. Проверь журнал setupapi.dev.log на стенде.",
        Fault::Device=>"Windows не подтвердила запуск виртуального USB-контроллера и его фильтра.",
        Fault::Service=>"Не удалось проверить или подготовить службу TrayPodsAap.",
        Fault::Start=>"Служба не подтвердила работу виртуального Bluetooth.",
        Fault::Busy=>"Компонент занят. Отключи виртуальные USB-устройства от USBip и повтори попытку.",
        Fault::UnknownOwner=>"Не удалось подтвердить принадлежность компонента этой установке. Проверь снимок стенда и журнал установки. Удалять его наугад опасно.",
        Fault::ReturnPending=>"Возврат ещё не завершён. Сохрани журнал. Проверь состояние устройства и повтори восстановление после перезагрузки стенда.",
        Fault::Reboot=>"Перезагрузи ПК и снова открой этот мастер. Если Windows завершила установку USBip, ты сможешь продолжить. При незавершённом откате мастер предложит восстановление.",
    }
}
pub fn run(arg: Option<&[u8]>) -> i32 {
    let (title, body, code) = match request(arg) {
        Ok(None) => return 0,
        Ok(Some(Outcome::Installed | Outcome::Unchanged)) => (
            "Виртуальный Bluetooth запущен",
            "Проверь звук и режимы AirPods на стенде. Для удаления сохрани эту версию установщика.",
            0,
        ),
        Ok(Some(Outcome::Removed | Outcome::Recovered | Outcome::Absent)) => (
            "Модуль удалён",
            "Операции с компонентами этой установки завершены. Проверь исходный адаптер на стенде.",
            0,
        ),
        Ok(Some(Outcome::RolledBack(e))) => (
            "Установку не удалось завершить. Изменения отменены",
            describe(e),
            3,
        ),
        Ok(Some(Outcome::Pending(Fault::Reboot))) => {
            ("Windows требуется перезагрузка", describe(Fault::Reboot), 4)
        }
        Ok(Some(Outcome::Pending(e))) => ("Возврат приостановлен", describe(e), 4),
        Err(e) => ("Операцию выполнить не удалось", describe(e), 5),
    };
    info(title, body, code != 0);
    code
}
