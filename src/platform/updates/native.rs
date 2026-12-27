//! Windows-only WinHTTP/BCrypt adapter. No command interpreter, telemetry or
//! certificate-validation bypass; no automatic replacement of running binaries.
#[cfg(test)]
use super::feed;
#[rustfmt::skip]
use super::feed::{
    asset_redirect, download_path, latest_version, manifest_digest, Edition, ManifestError,
    Version, HOST, LATEST_PATH, MANIFEST,
};
use rustic_calc_app::i18n::Lang;
use std::ffi::c_void;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use windows_sys::Win32::Networking::WinHttp::*;
use windows_sys::Win32::Security::Cryptography::*;
#[rustfmt::skip]
use windows_sys::Win32::System::Com::{
    CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE,
};
use windows_sys::Win32::UI::Shell::ShellExecuteW;
#[rustfmt::skip]
use windows_sys::Win32::UI::WindowsAndMessaging::{
    MessageBoxW, IDYES, MB_DEFBUTTON2, MB_ICONERROR, MB_ICONINFORMATION, MB_ICONQUESTION, MB_OK,
    MB_SETFOREGROUND, MB_YESNO, SW_SHOWNORMAL,
};

const MAX_METADATA: u64 = 1024 * 1024;
const MAX_PACKAGE: u64 = 256 * 1024 * 1024;
const MAX_REDIRECTS: usize = 5;
const FILE_SHARE_READ: u32 = 1;

static BUSY: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Failure {
    Network,
    Timeout,
    Http(u32),
    Metadata,
    Missing,
    Integrity,
    File,
    Origin,
    Worker,
    Launch,
}

type Result<T> = std::result::Result<T, Failure>;

fn localized<'a>(lang: Lang, ru: &'a str, en: &'a str) -> &'a str {
    match lang {
        Lang::Ru => ru,
        Lang::En => en,
    }
}

fn describe_failure(lang: Lang, failure: Failure) -> String {
    match failure {
        Failure::Http(status) => format!(
            "{} (HTTP {status}).",
            localized(
                lang,
                "GitHub не предоставил файл или сведения о выпуске",
                "GitHub did not provide the requested file or release metadata",
            )
        ),
        Failure::Network => localized(
            lang,
            "Не удалось подключиться к GitHub. Проверьте сеть и системные настройки прокси.",
            "Could not connect to GitHub. Check the network and system proxy configuration.",
        )
        .into(),
        Failure::Timeout => localized(
            lang,
            "Истекло время проверки или загрузки. Повторите попытку.",
            "The update operation timed out. Please try again.",
        )
        .into(),
        Failure::Metadata => localized(
            lang,
            "Недопустимый тег, адрес загрузки или формат контрольных сумм релиза.",
            "Invalid release tag, download address, or checksum manifest.",
        )
        .into(),
        Failure::Missing => localized(
            lang,
            "В новом выпуске нет файла для этой редакции. Установка другой редакции не выполняется.",
            "This edition is not present in the new release. No other edition will be installed.",
        )
        .into(),
        Failure::Integrity => localized(
            lang,
            "Проверка SHA-256 не пройдена. Файл не будет запущен или сохранён как проверенный.",
            "SHA-256 verification failed. The file will not be launched or saved as verified.",
        )
        .into(),
        Failure::File => localized(
            lang,
            "Не удалось сохранить обновление. Проверьте доступ к локальной папке приложения и свободное место.",
            "Could not save the update. Check local application folder access and free disk space.",
        )
        .into(),
        Failure::Origin => localized(
            lang,
            "Не удалось записать метку интернет-загрузки Windows. Файл не будет опубликован как готовое обновление.",
            "Could not record Windows download origin. The executable will not be published as a ready update.",
        )
        .into(),
        Failure::Worker => localized(
            lang,
            "Не удалось запустить фоновую проверку обновлений.",
            "Could not start the background update check.",
        )
        .into(),
        Failure::Launch => localized(
            lang,
            "Не удалось запустить проверенный файл. Он сохранён для ручного запуска.",
            "Could not launch the verified file. It is saved for manual launch.",
        )
        .into(),
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}

fn dialog(lang: Lang, text: &str, flags: u32) -> i32 {
    let title = wide(localized(
        lang,
        "Rustic Calc — обновление",
        "Rustic Calc — update",
    ));
    let text = wide(text);
    // SAFETY: NUL-terminated buffers live across this synchronous call.
    // No toolkit window is borrowed or disabled by the independent worker.
    unsafe {
        MessageBoxW(
            null_mut(),
            text.as_ptr(),
            title.as_ptr(),
            flags | MB_SETFOREGROUND,
        )
    }
}

fn error_dialog(lang: Lang, current: &str, failure: Failure, path: Option<&Path>) {
    let caption = localized(lang, "Установленная версия", "Installed version");
    let mut message = format!(
        "{caption}: {current}\n\n{}",
        describe_failure(lang, failure)
    );
    if let Some(path) = path {
        message.push_str(&format!("\n\n{}", path.display()));
    }
    dialog(lang, &message, MB_OK | MB_ICONERROR);
}

fn confirm(lang: Lang, message: &str) -> bool {
    dialog(lang, message, MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2) == IDYES
}

struct ResetBusy;

impl Drop for ResetBusy {
    fn drop(&mut self) {
        BUSY.store(false, Ordering::Release);
    }
}

pub(super) fn check(edition: Edition, lang: Lang, current: &'static str) {
    if BUSY
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        // A pending operation owns the check/download/launch dialogs.
        return;
    }
    let started = std::thread::Builder::new()
        .name("rustic-calc-update".into())
        .spawn(move || {
            let _guard = ResetBusy;
            if let Err(failure) = run_update(edition, lang, current) {
                error_dialog(lang, current, failure, None);
            }
        });
    if started.is_err() {
        BUSY.store(false, Ordering::Release);
        error_dialog(lang, current, Failure::Worker, None);
    }
}

fn installed_at(dir: &Path) -> bool {
    dir.join("unins000.exe").is_file() && dir.join("unins000.dat").is_file()
}

fn run_update(edition: Edition, lang: Lang, current: &str) -> Result<()> {
    let current_version = Version::parse(current).ok_or(Failure::Metadata)?;
    let exe = std::env::current_exe().map_err(|_| Failure::File)?;
    let installed = installed_at(exe.parent().ok_or(Failure::File)?);
    let response = Response::get(HOST, LATEST_PATH, current)?;
    if !redirect(response.status) {
        return Err(Failure::Http(response.status));
    }
    let version = latest_version(&response.location()?).ok_or(Failure::Metadata)?;
    drop(response);
    let version_caption = localized(lang, "Текущая версия", "Current version");
    if version <= current_version {
        let detail = localized(
            lang,
            "У вас последняя версия.",
            "You have the latest version.",
        );
        dialog(
            lang,
            &format!(
                "{version_caption}: {current} ({})\n\n{detail}",
                edition.name()
            ),
            MB_OK | MB_ICONINFORMATION,
        );
        return Ok(());
    }

    let filename = edition.filename(installed);
    let mut manifest = Vec::new();
    fetch_asset(version, MANIFEST, current, MAX_METADATA, |chunk| {
        manifest.extend_from_slice(chunk);
        Ok(())
    })?;
    let digest = manifest_digest(&manifest, filename).map_err(|e| match e {
        ManifestError::Malformed => Failure::Metadata,
        ManifestError::Missing => Failure::Missing,
    })?;

    let available = localized(lang, "Доступна новая версия", "New version available");
    let question = localized(
        lang,
        "Загрузить обновление и проверить SHA-256?",
        "Download the update and verify SHA-256?",
    );
    if !confirm(
        lang,
        &format!(
            "{version_caption}: {current} ({})\n{available}: {version}\n{filename}\n\n{question}",
            edition.name()
        ),
    ) {
        return Ok(());
    }
    let verified = save_update(edition, version, filename, current, digest)?;
    let downloaded = localized(
        lang,
        "Загрузка завершена. SHA-256 совпадает с опубликованной контрольной суммой. Подпись издателя не проверялась.",
        "Download complete. SHA-256 matches the published checksum. Publisher signing was not verified.",
    );
    let launch_question = if installed {
        localized(
            lang,
            "Запустить обычный установщик сейчас? Текущая программа автоматически не закрывается.",
            "Launch the standard installer now? The current program is not closed automatically.",
        )
    } else {
        localized(
            lang,
            "Запустить новый автономный EXE сейчас? Старый файл не заменяется.",
            "Launch the new standalone EXE now? The original file is not replaced.",
        )
    };
    if confirm(
        lang,
        &format!(
            "{version_caption}: {current}\n{available}: {version}\n\n{downloaded}\n\n{}\n\n{launch_question}",
            verified.path.display()
        ),
    ) {
        // The freshly reverified, internet-marked file is still locked
        // against writing/deletion. Normal Explorer open semantics let
        // Windows display downloaded-program warnings; no consent bypass.
        if launch_with_shell(&verified.path).is_err() {
            error_dialog(lang, current, Failure::Launch, Some(&verified.path));
        }
    }
    // Declining the second prompt leaves both the existing program and the
    // verified download untouched.
    Ok(())
}

fn launch_with_shell(path: &Path) -> Result<()> {
    let exe: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    let dir: Vec<u16> = path
        .parent()
        .ok_or(Failure::File)?
        .as_os_str()
        .encode_wide()
        .chain(Some(0))
        .collect();
    let verb = wide("open");
    // SAFETY: Own STA initialization on this dedicated worker thread.
    // The paths and verb are NUL-terminated and valid through the call.
    // A standard open operation applies Windows shell policy; no flags,
    // command interpreter, elevation verb or suppressed security prompts.
    unsafe {
        if CoInitializeEx(
            null(),
            (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) as u32,
        ) < 0
        {
            return Err(Failure::Launch);
        }
        let status = ShellExecuteW(
            null_mut(),
            verb.as_ptr(),
            exe.as_ptr(),
            null(),
            dir.as_ptr(),
            SW_SHOWNORMAL,
        ) as isize;
        CoUninitialize();
        if status <= 32 {
            return Err(Failure::Launch);
        }
    }
    Ok(())
}

struct Internet(*mut c_void);

impl Internet {
    fn new(raw: *mut c_void) -> Result<Self> {
        if raw.is_null() {
            Err(Failure::Network)
        } else {
            Ok(Self(raw))
        }
    }
}

impl Drop for Internet {
    fn drop(&mut self) {
        // SAFETY: The handle is owned, non-null, and closed exactly once.
        unsafe { WinHttpCloseHandle(self.0) };
    }
}

// Drop the request first, then its connection and parent session.
struct Response {
    request: Internet,
    _connection: Internet,
    _session: Internet,
    status: u32,
}

fn accepted(ok: i32) -> Result<()> {
    if ok == 0 {
        Err(Failure::Network)
    } else {
        Ok(())
    }
}

impl Response {
    fn get(host: &str, path: &str, current: &str) -> Result<Self> {
        let agent = wide(&format!("RusticCalc/{current}"));
        let host = wide(host);
        let path = wide(path);
        let verb = wide("GET");
        // SAFETY: All UTF-16 inputs have NUL terminators. Every native handle
        // is wrapped immediately. The session is synchronous and never
        // shared. WINHTTP_FLAG_SECURE uses default Windows TLS validation;
        // automatic redirects are disabled and handled by our allowlist.
        unsafe {
            let session = Internet::new(WinHttpOpen(
                agent.as_ptr(),
                WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
                null(),
                null(),
                0,
            ))?;
            accepted(WinHttpSetTimeouts(session.0, 5_000, 10_000, 10_000, 20_000))?;
            let connection = Internet::new(WinHttpConnect(session.0, host.as_ptr(), 443, 0))?;
            let request = Internet::new(WinHttpOpenRequest(
                connection.0,
                verb.as_ptr(),
                path.as_ptr(),
                null(),
                null(),
                null(),
                WINHTTP_FLAG_SECURE,
            ))?;
            let disabled = WINHTTP_DISABLE_REDIRECTS | WINHTTP_DISABLE_COOKIES;
            accepted(WinHttpSetOption(
                request.0,
                WINHTTP_OPTION_DISABLE_FEATURE,
                (&disabled as *const u32).cast(),
                std::mem::size_of::<u32>() as u32,
            ))?;
            accepted(WinHttpSendRequest(request.0, null(), 0, null(), 0, 0, 0))?;
            accepted(WinHttpReceiveResponse(request.0, null_mut()))?;
            let mut status = 0u32;
            let mut size = std::mem::size_of::<u32>() as u32;
            accepted(WinHttpQueryHeaders(
                request.0,
                WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                null(),
                (&mut status as *mut u32).cast(),
                &mut size,
                null_mut(),
            ))?;
            if size != std::mem::size_of::<u32>() as u32 {
                return Err(Failure::Metadata);
            }
            Ok(Self {
                request,
                _connection: connection,
                _session: session,
                status,
            })
        }
    }

    fn location(&self) -> Result<String> {
        let mut header = [0u16; 8193];
        let mut bytes = std::mem::size_of_val(&header) as u32;
        // SAFETY: The buffer is sized in bytes per WinHTTP's API; returned
        // length is checked before constructing a slice.
        let ok = unsafe {
            WinHttpQueryHeaders(
                self.request.0,
                WINHTTP_QUERY_LOCATION,
                null(),
                header.as_mut_ptr().cast(),
                &mut bytes,
                null_mut(),
            )
        };
        if ok == 0 || bytes % 2 != 0 || bytes as usize > std::mem::size_of_val(&header) {
            return Err(Failure::Metadata);
        }
        let length = bytes as usize / 2;
        let units = &header[..length];
        let units = units.strip_suffix(&[0]).unwrap_or(units);
        String::from_utf16(units).map_err(|_| Failure::Metadata)
    }

    fn stream(
        &self,
        max: u64,
        deadline: Instant,
        mut consume: impl FnMut(&[u8]) -> Result<()>,
    ) -> Result<()> {
        let mut total = 0u64;
        let mut chunk = [0u8; 64 * 1024];
        loop {
            if Instant::now() >= deadline {
                return Err(Failure::Timeout);
            }
            let mut read = 0;
            // SAFETY: A writable buffer of the supplied capacity and a valid
            // byte-count out pointer remain live across this synchronous read.
            accepted(unsafe {
                WinHttpReadData(
                    self.request.0,
                    chunk.as_mut_ptr().cast(),
                    chunk.len() as u32,
                    &mut read,
                )
            })?;
            let data = chunk.get(..read as usize).ok_or(Failure::Integrity)?;
            if data.is_empty() {
                if total == 0 {
                    return Err(Failure::Integrity);
                }
                return Ok(());
            }
            total += data.len() as u64;
            if total > max {
                return Err(Failure::Integrity);
            }
            consume(data)?;
        }
    }
}

fn redirect(status: u32) -> bool {
    matches!(status, 301 | 302 | 303 | 307 | 308)
}

fn fetch_asset(
    version: Version,
    name: &str,
    current: &str,
    max: u64,
    consume: impl FnMut(&[u8]) -> Result<()>,
) -> Result<()> {
    let original = download_path(version, name);
    let mut host = HOST.to_owned();
    let mut path = original.clone();
    let deadline = Instant::now() + Duration::from_secs(300);
    for _ in 0..=MAX_REDIRECTS {
        if Instant::now() >= deadline {
            return Err(Failure::Timeout);
        }
        let response = Response::get(&host, &path, current)?;
        if response.status == 200 {
            return response.stream(max, deadline, consume);
        }
        if !redirect(response.status) {
            return Err(Failure::Http(response.status));
        }
        let location = response.location()?;
        let next = asset_redirect(&location, &original).ok_or(Failure::Metadata)?;
        host = next.host.to_owned();
        path = next.path.to_owned();
    }
    Err(Failure::Metadata)
}

struct Hash256 {
    hash: BCRYPT_HASH_HANDLE,
    algorithm: BCRYPT_ALG_HANDLE,
}

fn bcrypt_ok(status: i32) -> Result<()> {
    if status < 0 {
        Err(Failure::Integrity)
    } else {
        Ok(())
    }
}

impl Hash256 {
    fn new() -> Result<Self> {
        let mut algorithm = null_mut();
        let mut hash = null_mut();
        // SAFETY: Request the Windows SHA-256 provider. On Windows 10 and
        // later BCryptCreateHash can own its hash-object buffer (NULL, 0).
        unsafe {
            bcrypt_ok(BCryptOpenAlgorithmProvider(
                &mut algorithm,
                BCRYPT_SHA256_ALGORITHM,
                null(),
                0,
            ))?;
            let result = BCryptCreateHash(algorithm, &mut hash, null_mut(), 0, null(), 0, 0);
            if result < 0 {
                BCryptCloseAlgorithmProvider(algorithm, 0);
                return Err(Failure::Integrity);
            }
        }
        Ok(Self { hash, algorithm })
    }

    fn update(&mut self, data: &[u8]) -> Result<()> {
        let len = u32::try_from(data.len()).map_err(|_| Failure::Integrity)?;
        // SAFETY: BCrypt consumes only the supplied read-only bytes; handle
        // remains live and is exclusively used by this worker.
        bcrypt_ok(unsafe { BCryptHashData(self.hash, data.as_ptr(), len, 0) })
    }

    fn finish(self) -> Result<[u8; 32]> {
        let mut digest = [0; 32];
        // SAFETY: The SHA-256 provider writes exactly 32 digest bytes.
        bcrypt_ok(unsafe {
            BCryptFinishHash(self.hash, digest.as_mut_ptr(), digest.len() as u32, 0)
        })?;
        Ok(digest)
    }
}

impl Drop for Hash256 {
    fn drop(&mut self) {
        // SAFETY: These owned handles are closed once, in dependency order.
        unsafe {
            BCryptDestroyHash(self.hash);
            BCryptCloseAlgorithmProvider(self.algorithm, 0);
        }
    }
}

// The final filename only appears after a completed, verified transfer.
struct Stage {
    folder: PathBuf,
    temporary: PathBuf,
    final_path: PathBuf,
    published: bool,
    keep: bool,
}

impl Stage {
    fn new(edition: Edition, version: Version, filename: &str) -> Result<Self> {
        let app_data = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .ok_or(Failure::File)?;
        let root = app_data.join("Rustic Calc").join("updates");
        fs::create_dir_all(&root).map_err(|_| Failure::File)?;
        let mut random = [0u8; 16];
        // SAFETY: The system RNG receives a valid output buffer and no
        // algorithm handle when BCRYPT_USE_SYSTEM_PREFERRED_RNG is selected.
        bcrypt_ok(unsafe {
            BCryptGenRandom(
                null_mut(),
                random.as_mut_ptr(),
                random.len() as u32,
                BCRYPT_USE_SYSTEM_PREFERRED_RNG,
            )
        })
        .map_err(|_| Failure::File)?;
        let suffix: String = random.iter().map(|b| format!("{b:02x}")).collect();
        let folder = root.join(format!("v{version}-{}-{suffix}", edition.name()));
        // Atomic new directory: do not reuse an old package or replace a file.
        fs::create_dir(&folder).map_err(|_| Failure::File)?;
        Ok(Self {
            temporary: folder.join("download.partial"),
            final_path: folder.join(filename),
            folder,
            published: false,
            keep: false,
        })
    }
}

impl Drop for Stage {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.temporary);
        if !self.keep {
            if self.published {
                let _ = fs::remove_file(&self.final_path);
            }
            let _ = fs::remove_dir(&self.folder);
        }
    }
}

struct Verified {
    path: PathBuf,
    // Preserve the fresh re-verification until the explicit launch handoff.
    _lock: File,
}

fn verify(mut file: &File, expected: &[u8; 32]) -> Result<()> {
    let mut hash = Hash256::new()?;
    let mut buffer = [0u8; 64 * 1024];
    let mut total = 0u64;
    loop {
        let size = file.read(&mut buffer).map_err(|_| Failure::File)?;
        if size == 0 {
            break;
        }
        total += size as u64;
        if total > MAX_PACKAGE {
            return Err(Failure::Integrity);
        }
        hash.update(&buffer[..size])?;
    }
    if total == 0 || &hash.finish()? != expected {
        return Err(Failure::Integrity);
    }
    Ok(())
}

fn mark_internet_download(path: &Path, version: Version, filename: &str) -> Result<()> {
    // WinHTTP is a transport, not the Windows download UI. Add the conventional
    // NTFS Zone.Identifier stream before publishing the executable so Explorer
    // can apply its internet-zone policy to this unsigned release.
    let mut stream = path.as_os_str().to_os_string();
    stream.push(":Zone.Identifier");
    let mut zone = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(stream)
        .map_err(|_| Failure::Origin)?;
    let source = format!("https://{HOST}{}", download_path(version, filename));
    write!(zone, "[ZoneTransfer]\r\nZoneId=3\r\nHostUrl={source}\r\n")
        .map_err(|_| Failure::Origin)?;
    zone.sync_all().map_err(|_| Failure::Origin)
}

fn save_update(
    edition: Edition,
    version: Version,
    filename: &str,
    current: &str,
    expected: [u8; 32],
) -> Result<Verified> {
    let mut stage = Stage::new(edition, version, filename)?;
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .share_mode(0)
        .open(&stage.temporary)
        .map_err(|_| Failure::File)?;
    let mut hash = Hash256::new()?;
    fetch_asset(version, filename, current, MAX_PACKAGE, |chunk| {
        hash.update(chunk)?;
        file.write_all(chunk).map_err(|_| Failure::File)
    })?;
    if hash.finish()? != expected {
        return Err(Failure::Integrity);
    }
    file.sync_all().map_err(|_| Failure::File)?;
    drop(file);
    mark_internet_download(&stage.temporary, version, filename)?;
    // A hard link publishes the same completed, internet-marked file without
    // overwriting any preexisting destination. If the filesystem cannot
    // support the required download-origin and no-overwrite semantics, fail.
    fs::hard_link(&stage.temporary, &stage.final_path).map_err(|_| Failure::File)?;
    stage.published = true;
    fs::remove_file(&stage.temporary).map_err(|_| Failure::File)?;
    let lock = OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .open(&stage.final_path)
        .map_err(|_| Failure::File)?;
    verify(&lock, &expected)?;
    stage.keep = true;
    Ok(Verified {
        path: stage.final_path.clone(),
        _lock: lock,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_sha256_matches_known_vector() {
        let mut hash = Hash256::new().unwrap();
        hash.update(b"a").unwrap();
        hash.update(b"bc").unwrap();
        assert_eq!(
            hash.finish().unwrap(),
            feed::decode_sha256("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")
                .unwrap()
        );
    }
}
