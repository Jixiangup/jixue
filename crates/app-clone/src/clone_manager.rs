use std::{
    cmp::Ordering,
    collections::HashSet,
    fs::{self, File, OpenOptions},
    io::Write,
    os::unix::fs::{DirBuilderExt, OpenOptionsExt, symlink},
    path::{Path, PathBuf},
    process::Command,
    sync::Arc,
};

use anyhow::{Context, Result, ensure};
use fs2::FileExt;
use plist::Value;
use serde::{Deserialize, Serialize};

const WECHAT_ID: &str = "com.tencent.xinWeChat";

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub(crate) struct Version {
    pub(crate) release: String,
    pub(crate) build: String,
}

impl Version {
    pub(crate) fn display(&self) -> String {
        format!("{} ({})", self.release, self.build)
    }

    fn compare(&self, other: &Self) -> Result<Ordering> {
        fn components(value: &str) -> Result<Vec<u64>> {
            ensure!(value.len() <= 100, "版本号过长");
            value
                .split('.')
                .map(|part| {
                    ensure!(
                        !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit()),
                        "无法比较版本号：{value}"
                    );
                    part.parse().context("版本号数值过大")
                })
                .collect()
        }
        fn compare_parts(left: Vec<u64>, right: Vec<u64>) -> Ordering {
            (0..left.len().max(right.len()))
                .map(|position| {
                    left.get(position)
                        .copied()
                        .unwrap_or_default()
                        .cmp(&right.get(position).copied().unwrap_or_default())
                })
                .find(|ordering| *ordering != Ordering::Equal)
                .unwrap_or(Ordering::Equal)
        }
        let release = compare_parts(components(&self.release)?, components(&other.release)?);
        let build = compare_parts(components(&self.build)?, components(&other.build)?);
        Ok(release.then(build))
    }
}

#[derive(Clone, Debug)]
pub(crate) struct AppInfo {
    pub(crate) path: PathBuf,
    pub(crate) bundle_id: String,
    pub(crate) version: Version,
}

impl AppInfo {
    fn read(path: &Path) -> Result<Self> {
        let path = path
            .canonicalize()
            .with_context(|| format!("找不到应用：{}", path.display()))?;
        ensure!(
            path.extension().is_some_and(|extension| extension == "app"),
            "请选择 .app 应用程序"
        );
        for component in [path.join("Contents"), path.join("Contents/Info.plist")] {
            ensure!(
                !fs::symlink_metadata(&component)?.file_type().is_symlink(),
                "应用的 Contents 或 Info.plist 不能是符号链接"
            );
        }
        let value =
            Value::from_file(path.join("Contents/Info.plist")).context("无法读取应用信息")?;
        let dictionary = value.as_dictionary().context("应用信息格式错误")?;
        let string = |key: &str| -> Result<String> {
            let value = dictionary
                .get(key)
                .and_then(Value::as_string)
                .with_context(|| format!("应用缺少字段：{key}"))?;
            ensure!(!value.is_empty(), "应用字段不能为空：{key}");
            Ok(value.to_owned())
        };
        let executable = string("CFBundleExecutable")?;
        ensure!(
            Path::new(&executable).components().count() == 1 && !executable.starts_with('.'),
            "应用可执行文件名不合法"
        );
        ensure!(
            path.join("Contents/MacOS").join(executable).is_file(),
            "找不到应用主程序"
        );
        Ok(Self {
            path,
            bundle_id: string("CFBundleIdentifier")?,
            version: Version {
                release: string("CFBundleShortVersionString")?,
                build: string("CFBundleVersion")?,
            },
        })
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub(crate) struct CloneRecord {
    pub(crate) slot: u32,
    pub(crate) bundle_id: String,
    pub(crate) generation: String,
    pub(crate) version: Version,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) display_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) entry_directory: Option<PathBuf>,
}

impl CloneRecord {
    pub(crate) fn name(&self) -> String {
        self.display_name
            .clone()
            .unwrap_or_else(|| format!("微信分身 {}", self.slot))
    }
    fn filename(&self) -> String {
        self.display_name
            .as_ref()
            .map(|name| format!("{name}.app"))
            .unwrap_or_else(|| format!("WeChat-{}.app", self.slot))
    }
}

#[derive(Clone, Default)]
pub(crate) struct CreateOptions {
    pub(crate) name: Option<String>,
    pub(crate) bundle_id: Option<String>,
    pub(crate) entry_directory: Option<PathBuf>,
}

#[derive(Clone, Debug)]
pub(crate) struct CreateDefaults {
    pub(crate) name: String,
    pub(crate) bundle_id: String,
    pub(crate) entry_directory: PathBuf,
    pub(crate) versions_directory: PathBuf,
}

#[derive(Clone, Debug)]
pub(crate) struct CloneStatus {
    pub(crate) record: CloneRecord,
    pub(crate) running: bool,
    pub(crate) update_available: bool,
    pub(crate) problem: Option<String>,
    pub(crate) entry_path: PathBuf,
    pub(crate) application_path: PathBuf,
}

#[derive(Clone, Debug)]
pub(crate) struct Snapshot {
    pub(crate) source: Option<AppInfo>,
    pub(crate) source_problem: Option<String>,
    pub(crate) clones: Vec<CloneStatus>,
    pub(crate) management_directory: PathBuf,
    pub(crate) defaults: CreateDefaults,
}

#[derive(Clone, Deserialize, Serialize)]
struct Settings {
    schema_version: u32,
    source: Option<PathBuf>,
    clones: Vec<CloneRecord>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            schema_version: 1,
            source: None,
            clones: Vec::new(),
        }
    }
}

trait Platform: Send + Sync {
    fn prepare(&self, source: &Path, target: &Path, record: &CloneRecord) -> Result<()>;
    fn process_paths(&self) -> Result<Vec<PathBuf>>;
    fn launch(&self, path: &Path) -> Result<()>;
    fn existing_identity(&self, _: &str) -> Result<Option<String>> {
        Ok(None)
    }
}

struct MacPlatform;

fn run(command: &mut Command, description: &str) -> Result<()> {
    let output = command
        .output()
        .with_context(|| format!("{description}：无法执行系统命令"))?;
    ensure!(
        output.status.success(),
        "{description}失败：{}",
        String::from_utf8_lossy(&output.stderr).trim()
    );
    Ok(())
}

impl Platform for MacPlatform {
    fn existing_identity(&self, bundle_id: &str) -> Result<Option<String>> {
        let container = home_directory()?.join("Library/Containers").join(bundle_id);
        match fs::symlink_metadata(&container) {
            Ok(_) => return Ok(Some(format!("已有数据目录：{}", container.display()))),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error).context("无法检查同 ID 的已有数据目录"),
        }
        let output = Command::new("/usr/bin/mdfind")
            .args([
                "-0",
                &format!("kMDItemCFBundleIdentifier == \"{bundle_id}\"cd"),
            ])
            .output()
            .context("无法检查分身 ID 是否已被系统应用使用")?;
        ensure!(output.status.success(), "系统应用 ID 检查失败，请稍后重试");
        for bytes in output
            .stdout
            .split(|byte| *byte == 0)
            .filter(|bytes| !bytes.is_empty())
        {
            use std::os::unix::ffi::OsStrExt;
            let path = PathBuf::from(std::ffi::OsStr::from_bytes(bytes));
            if path.is_dir() && path.extension().is_some_and(|extension| extension == "app") {
                let information = AppInfo::read(&path).with_context(|| {
                    format!("系统找到同 ID 的应用，但无法校验：{}", path.display())
                })?;
                if information.bundle_id.eq_ignore_ascii_case(bundle_id) {
                    return Ok(Some(format!("已有应用：{}", path.display())));
                }
            }
        }
        Ok(None)
    }
    fn prepare(&self, source: &Path, target: &Path, record: &CloneRecord) -> Result<()> {
        run(
            Command::new("/usr/bin/codesign")
                .args([
                    "--verify",
                    "--deep",
                    "--strict",
                    "-R=anchor apple generic and identifier \"com.tencent.xinWeChat\"",
                ])
                .arg(source),
            "验证官方微信签名",
        )?;
        // The App Store leaf certificate belongs to Apple; use the verified team identifier for Tencent's identity.
        let signature = Command::new("/usr/bin/codesign")
            .args(["-d", "--verbose=4"])
            .arg(source)
            .output()
            .context("无法读取官方微信签名团队")?;
        ensure!(
            signature.status.success()
                && String::from_utf8_lossy(&signature.stderr)
                    .lines()
                    .any(|line| line.trim() == "TeamIdentifier=5A4RE8SF68"),
            "来源应用未通过腾讯签名团队校验"
        );
        run(
            Command::new("/usr/bin/ditto").arg(source).arg(target),
            "复制应用",
        )?;
        rewrite_identity(target, record)?;
        // Do not register copied extensions or URL schemes that could steal official app associations.
        let plugins = target.join("Contents/PlugIns");
        if plugins.exists() {
            fs::remove_dir_all(plugins).context("无法移除副本扩展")?;
        }
        // An ad-hoc signature cannot claim entitlements tied to Tencent's developer identity.
        run(
            Command::new("/usr/bin/codesign")
                .args(["--force", "--deep", "--sign", "-", "--timestamp=none"])
                .arg(target),
            "为分身重新签名",
        )?;
        run(
            Command::new("/usr/bin/codesign")
                .args(["--verify", "--deep", "--strict"])
                .arg(target),
            "校验分身签名",
        )
    }

    fn process_paths(&self) -> Result<Vec<PathBuf>> {
        let output = Command::new("/bin/ps")
            .args(["-axo", "comm="])
            .output()
            .context("无法检查分身是否运行")?;
        ensure!(output.status.success(), "无法读取运行中的进程");
        Ok(String::from_utf8(output.stdout)?
            .lines()
            .map(|line| PathBuf::from(line.trim()))
            .collect())
    }

    fn launch(&self, path: &Path) -> Result<()> {
        run(
            Command::new("/usr/bin/open").arg("-n").arg(path),
            "请求启动分身",
        )
    }
}

fn rewrite_identity(target: &Path, record: &CloneRecord) -> Result<()> {
    let information = target.join("Contents/Info.plist");
    let mut value = Value::from_file(&information)?;
    let dictionary = value.as_dictionary_mut().context("应用信息格式错误")?;
    dictionary.insert(
        "CFBundleIdentifier".into(),
        Value::String(record.bundle_id.clone()),
    );
    for key in ["CFBundleName", "CFBundleDisplayName"] {
        dictionary.insert(key.into(), Value::String(record.name()));
    }
    for key in ["CFBundleURLTypes", "CFBundleDocumentTypes"] {
        dictionary.remove(key);
    }
    value.to_file_xml(information).context("写入分身标识失败")?;
    let resources = target.join("Contents/Resources");
    if resources.exists() {
        ensure!(
            !fs::symlink_metadata(&resources)?.file_type().is_symlink(),
            "应用资源目录不能是符号链接"
        );
        for entry in fs::read_dir(resources)? {
            let entry = entry?;
            if entry
                .path()
                .extension()
                .is_some_and(|extension| extension == "lproj")
                && entry.file_type()?.is_dir()
            {
                let strings = entry.path().join("InfoPlist.strings");
                if strings.exists() {
                    ensure!(
                        !fs::symlink_metadata(&strings)?.file_type().is_symlink(),
                        "本地化应用信息不能是符号链接"
                    );
                    run(
                        Command::new("/usr/bin/plutil")
                            .args(["-convert", "xml1"])
                            .arg(&strings),
                        "读取本地化应用名称",
                    )?;
                    let mut localized = Value::from_file(&strings)?;
                    let dictionary = localized
                        .as_dictionary_mut()
                        .context("本地化应用信息格式错误")?;
                    for key in ["CFBundleName", "CFBundleDisplayName"] {
                        dictionary.insert(key.into(), Value::String(record.name()));
                    }
                    localized.to_file_xml(strings)?;
                }
            }
        }
    }
    Ok(())
}

#[derive(Clone)]
pub(crate) struct CloneManager {
    root: PathBuf,
    platform: Arc<dyn Platform>,
}

struct ManagerLock(File);

impl Drop for ManagerLock {
    fn drop(&mut self) {
        // Unlock explicitly so children forked by other threads cannot retain the lock until exec.
        if let Err(error) = FileExt::unlock(&self.0) {
            eprintln!("Failed to release clone operation lock: {error}");
        }
    }
}

impl CloneManager {
    pub(crate) fn new(root: PathBuf) -> Result<Self> {
        managed_directory(&root)?;
        Ok(Self {
            root: root.canonicalize()?,
            platform: Arc::new(MacPlatform),
        })
    }

    pub(crate) fn default_root() -> Result<PathBuf> {
        Ok(home_directory()?.join("Library/Application Support/Jixue"))
    }

    pub(crate) fn apps_directory(&self) -> PathBuf {
        self.root.join("apps")
    }

    pub(crate) fn management_directory(&self) -> &Path {
        &self.root
    }

    pub(crate) fn entry_path(&self, record: &CloneRecord) -> PathBuf {
        record
            .entry_directory
            .clone()
            .unwrap_or_else(|| self.apps_directory())
            .join(record.filename())
    }

    fn defaults(&self, settings: &Settings) -> Result<CreateDefaults> {
        let slot = next_slot(settings)?;
        let mut suffix = slot;
        while settings
            .clones
            .iter()
            .any(|record| record.bundle_id.eq_ignore_ascii_case(&bundle_id(suffix)))
        {
            suffix = suffix.checked_add(1).context("可用的分身 ID 已达上限")?;
        }
        Ok(CreateDefaults {
            name: format!("微信分身 {slot}"),
            bundle_id: bundle_id(suffix),
            entry_directory: self.apps_directory(),
            versions_directory: self.root.join("versions"),
        })
    }

    fn lock(&self) -> Result<ManagerLock> {
        managed_directory(&self.root)?;
        for name in ["apps", "versions"] {
            managed_directory(&self.root.join(name))?;
        }
        let path = self.root.join("manager.lock");
        reject_special_file(&path)?;
        let lock = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .mode(0o600)
            .open(path)?;
        lock.try_lock_exclusive()
            .context("另一个积雪进程正在操作分身，请稍后重试")?;
        Ok(ManagerLock(lock))
    }

    fn load(&self) -> Result<Settings> {
        let path = self.root.join("settings.json");
        reject_special_file(&path)?;
        let settings: Settings = match fs::read(path) {
            Ok(bytes) => serde_json::from_slice(&bytes)
                .context("分身配置已损坏；请保留文件并检查，不要重新创建分身")?,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Settings::default(),
            Err(error) => return Err(error).context("读取分身配置失败"),
        };
        ensure!(settings.schema_version == 1, "不支持该配置版本");
        let mut slots = HashSet::new();
        let mut identifiers = HashSet::new();
        for record in &settings.clones {
            ensure!(
                record.slot >= 2 && slots.insert(record.slot),
                "分身编号重复或无效"
            );
            ensure!(
                identifiers.insert(record.bundle_id.to_ascii_lowercase()),
                "分身 ID 重复；停止操作以保护原有数据"
            );
            validate_bundle_id(&record.bundle_id)?;
            if let Some(name) = &record.display_name {
                validate_name(name)?;
            }
            if let Some(directory) = &record.entry_directory {
                ensure!(
                    directory.is_absolute()
                        && !directory.components().any(|component| matches!(
                            component,
                            std::path::Component::ParentDir | std::path::Component::CurDir
                        )),
                    "分身入口目录路径不合法"
                );
                validate_entry_directory(directory, &self.root)?;
            }
            ensure!(
                record.generation.starts_with("build-")
                    && record.generation.len() <= 80
                    && record
                        .generation
                        .bytes()
                        .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-'),
                "分身版本路径不合法"
            );
        }
        Ok(settings)
    }

    fn save(&self, settings: &Settings) -> Result<()> {
        let mut file = tempfile::NamedTempFile::new_in(&self.root)?;
        serde_json::to_writer_pretty(&mut file, settings)?;
        file.write_all(b"\n")?;
        file.as_file().sync_all()?;
        file.persist(self.root.join("settings.json"))
            .context("保存分身配置失败")?;
        Ok(())
    }

    fn source(&self, settings: &Settings) -> Result<AppInfo> {
        let path = match settings.source.as_ref() {
            Some(path) => path.clone(),
            None => [
                PathBuf::from("/Applications/WeChat.app"),
                PathBuf::from("/Applications/微信.app"),
                home_directory()?.join("Applications/WeChat.app"),
            ]
            .into_iter()
            .find(|path| path.exists())
            .context("没有找到微信，请选择官方微信应用")?,
        };
        let information = AppInfo::read(&path)?;
        ensure!(
            information.bundle_id == WECHAT_ID,
            "当前仅适配官方微信，请选择原版微信应用"
        );
        Ok(information)
    }

    fn bundle_path(&self, record: &CloneRecord) -> PathBuf {
        self.root
            .join("versions")
            .join(&record.generation)
            .join(record.filename())
    }

    fn validate_clone(&self, record: &CloneRecord) -> Result<()> {
        let generation = self.root.join("versions").join(&record.generation);
        ensure!(
            !fs::symlink_metadata(&generation)?.file_type().is_symlink(),
            "分身版本目录不能是符号链接"
        );
        let information = AppInfo::read(&self.bundle_path(record))?;
        ensure!(
            information.path.starts_with(generation.canonicalize()?),
            "分身路径超出版本目录"
        );
        ensure!(
            information.bundle_id == record.bundle_id && information.version == record.version,
            "分身文件与记录不一致；请检查是否被微信自更新覆盖"
        );
        Ok(())
    }

    fn repair_entry(&self, record: &CloneRecord) -> Result<PathBuf> {
        let entry = self.entry_path(record);
        let parent = entry.parent().context("分身入口缺少父目录")?;
        ensure!(
            parent.is_dir() && parent.canonicalize()? == parent,
            "分身入口目录已移动或不可用：{}",
            parent.display()
        );
        let target = self.bundle_path(record);
        match fs::symlink_metadata(&entry) {
            Ok(metadata) => {
                ensure!(
                    metadata.file_type().is_symlink(),
                    "启动入口已被其他文件占用：{}",
                    entry.display()
                );
                let existing = fs::read_link(&entry)?;
                if existing == target {
                    return Ok(entry);
                }
                ensure!(
                    existing.starts_with(self.root.join("versions")),
                    "启动入口指向其他应用，停止覆盖"
                );
                if existing.exists() {
                    ensure!(
                        AppInfo::read(&existing)?
                            .bundle_id
                            .eq_ignore_ascii_case(&record.bundle_id),
                        "应用入口指向了另一个分身，停止覆盖"
                    );
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
        let temporary = tempfile::tempdir_in(parent)?;
        let link = temporary.path().join("entry");
        symlink(target, &link)?;
        fs::rename(link, &entry).context("更新启动入口失败；再次刷新会重试修复")?;
        Ok(entry)
    }

    fn running(&self, record: &CloneRecord) -> Result<bool> {
        let versions = self.root.join("versions");
        let filename = record.filename();
        let active = self.bundle_path(record);
        for path in self.platform.process_paths()? {
            if path.starts_with(&active) {
                return Ok(true);
            }
            let Ok(relative) = path.strip_prefix(&versions) else {
                continue;
            };
            let mut components = relative.components();
            let (Some(generation), Some(bundle)) = (components.next(), components.next()) else {
                continue;
            };
            if bundle.as_os_str() == filename.as_str() {
                let application = versions.join(generation).join(&filename);
                let information = AppInfo::read(&application)
                    .context("无法确认旧版本进程的分身 ID，请先退出同名分身")?;
                if information
                    .bundle_id
                    .eq_ignore_ascii_case(&record.bundle_id)
                {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }

    pub(crate) fn snapshot(&self) -> Result<Snapshot> {
        let _lock = self.lock()?;
        let settings = self.load()?;
        let (source, source_problem) = match self.source(&settings) {
            Ok(source) => (Some(source), None),
            Err(error) => (None, Some(format!("{error:#}"))),
        };
        let clones = settings
            .clones
            .iter()
            .map(|record| -> Result<CloneStatus> {
                let problem = self
                    .validate_clone(record)
                    .and_then(|()| self.repair_entry(record).map(|_| ()))
                    .err()
                    .map(|error| format!("{error:#}"));
                let update_available = source.as_ref().is_some_and(|source| {
                    source
                        .version
                        .compare(&record.version)
                        .is_ok_and(|ordering| ordering == Ordering::Greater)
                });
                Ok(CloneStatus {
                    record: record.clone(),
                    running: self.running(record)?,
                    update_available,
                    problem,
                    entry_path: self.entry_path(record),
                    application_path: self.bundle_path(record),
                })
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(Snapshot {
            source,
            source_problem,
            clones,
            management_directory: self.root.clone(),
            defaults: self.defaults(&settings)?,
        })
    }

    pub(crate) fn select_source(&self, path: PathBuf) -> Result<()> {
        let _lock = self.lock()?;
        let mut settings = self.load()?;
        settings.source = Some(path.canonicalize().context("选择的应用不存在")?);
        self.source(&settings)?;
        self.save(&settings)
    }

    pub(crate) fn create(&self, options: CreateOptions) -> Result<CloneRecord> {
        let _lock = self.lock()?;
        let mut settings = self.load()?;
        let defaults = self.defaults(&settings)?;
        let name = options.name.unwrap_or(defaults.name).trim().to_owned();
        let identifier = options
            .bundle_id
            .unwrap_or(defaults.bundle_id)
            .trim()
            .to_owned();
        validate_name(&name)?;
        validate_bundle_id(&identifier)?;
        ensure!(
            !settings
                .clones
                .iter()
                .any(|record| record.bundle_id.eq_ignore_ascii_case(&identifier)),
            "分身 ID 已被已有分身使用，请换一个 ID"
        );
        if let Some(existing) = self.platform.existing_identity(&identifier)? {
            anyhow::bail!("分身 ID 已被使用，请换一个 ID。{existing}");
        }
        let directory =
            expand_user_path(&options.entry_directory.unwrap_or(defaults.entry_directory))?;
        let directory = directory
            .canonicalize()
            .context("入口目录不存在，请选择已有文件夹")?;
        ensure!(directory.is_dir(), "入口目录必须是文件夹");
        validate_entry_directory(&directory, &self.root)?;
        let record = CloneRecord {
            slot: next_slot(&settings)?,
            bundle_id: identifier,
            generation: String::new(),
            version: self.source(&settings)?.version,
            display_name: Some(name),
            entry_directory: Some(directory),
        };
        let entry = self.entry_path(&record);
        match fs::symlink_metadata(&entry) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error).context("无法检查应用入口"),
            Ok(_) => anyhow::bail!(
                "入口位置已有文件，请修改分身名称或入口目录：{}",
                entry.display()
            ),
        }
        let record = self.build(&settings, record)?;
        settings.clones.push(record.clone());
        self.save(&settings)?;
        self.repair_entry(&record)?;
        Ok(record)
    }

    fn build(&self, settings: &Settings, mut record: CloneRecord) -> Result<CloneRecord> {
        let source = self.source(settings)?;
        let directory = tempfile::Builder::new()
            .prefix("build-")
            .tempdir_in(self.root.join("versions"))?;
        let generation = directory
            .path()
            .file_name()
            .and_then(|name| name.to_str())
            .context("版本目录名无效")?
            .to_owned();
        record.generation = generation;
        record.version = source.version.clone();
        let target = directory.path().join(record.filename());
        self.platform.prepare(&source.path, &target, &record)?;
        ensure!(
            self.source(settings)?.version == source.version,
            "复制期间官方微信已更新，请重新操作"
        );
        self.validate_clone(&record)?;
        // Settings are authoritative. Prepare the full bundle before committing, so a crash only leaves an unreferenced version.
        let _retained_directory = directory.keep();
        Ok(record)
    }

    pub(crate) fn update(&self, slot: u32) -> Result<()> {
        let _lock = self.lock()?;
        let mut settings = self.load()?;
        let position = settings
            .clones
            .iter()
            .position(|record| record.slot == slot)
            .context("没有找到这个分身")?;
        let old = settings.clones.get(position).context("分身记录不存在")?;
        ensure!(!self.running(old)?, "请先完全退出{}，再更新", old.name());
        let ordering = self.source(&settings)?.version.compare(&old.version)?;
        ensure!(
            ordering != Ordering::Less,
            "官方微信版本比当前分身旧，已阻止降级以保护数据"
        );
        ensure!(ordering != Ordering::Equal, "分身已经是当前官方版本");
        let record = self.build(&settings, old.clone())?;
        ensure!(
            !self.running(&record)?,
            "复制期间分身被启动，请先退出再更新"
        );
        *settings
            .clones
            .get_mut(position)
            .context("分身记录不存在")? = record.clone();
        self.save(&settings)?;
        self.repair_entry(&record)?;
        Ok(())
    }

    pub(crate) fn launch(&self, slot: u32) -> Result<()> {
        let _lock = self.lock()?;
        let settings = self.load()?;
        let record = settings
            .clones
            .iter()
            .find(|record| record.slot == slot)
            .context("没有找到这个分身")?;
        self.validate_clone(record)?;
        let entry = self.repair_entry(record)?;
        ensure!(
            !self.running(record)?,
            "这个分身已在运行，请从 Dock 切换到它"
        );
        self.platform.launch(&entry)
    }

    pub(crate) fn reveal(&self, slot: u32) -> Result<()> {
        let _lock = self.lock()?;
        let settings = self.load()?;
        let record = settings
            .clones
            .iter()
            .find(|record| record.slot == slot)
            .context("没有找到这个分身")?;
        let entry = self.entry_path(record);
        fs::symlink_metadata(&entry).context("应用入口不存在，请先打开管理目录检查")?;
        run(
            Command::new("/usr/bin/open").arg("-R").arg(entry),
            "在访达中显示分身",
        )
    }

    pub(crate) fn shortcut(&self, slot: u32, directory: &Path) -> Result<PathBuf> {
        let _lock = self.lock()?;
        let settings = self.load()?;
        let record = settings
            .clones
            .iter()
            .find(|record| record.slot == slot)
            .context("没有找到这个分身")?;
        self.validate_clone(record)?;
        let target = self.repair_entry(record)?;
        ensure!(
            directory.is_dir(),
            "快捷方式目录不存在：{}",
            directory.display()
        );
        let shortcut = directory.join(format!("{}.app", record.name()));
        match fs::symlink_metadata(&shortcut) {
            Ok(_) => {
                ensure!(
                    fs::read_link(&shortcut).is_ok_and(|existing| existing == target),
                    "快捷方式位置已有其他文件，未覆盖：{}",
                    shortcut.display()
                );
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                symlink(target, &shortcut)?
            }
            Err(error) => return Err(error.into()),
        }
        Ok(shortcut)
    }
}

pub(crate) fn home_directory() -> Result<PathBuf> {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .context("无法获取用户目录，请使用 --data-dir 指定数据目录")
}

fn bundle_id(slot: u32) -> String {
    format!("local.jixue.wechat.clone{slot}")
}

fn next_slot(settings: &Settings) -> Result<u32> {
    settings
        .clones
        .iter()
        .map(|record| record.slot)
        .max()
        .unwrap_or(1)
        .checked_add(1)
        .context("分身编号已达上限")
}

pub(crate) fn validate_name(name: &str) -> Result<()> {
    ensure!(!name.trim().is_empty(), "请填写分身名称");
    ensure!(name == name.trim(), "分身名称前后不能有空格");
    ensure!(name.len() <= 200, "分身名称过长，请缩短名称");
    ensure!(
        !name.starts_with('.')
            && !name.to_ascii_lowercase().ends_with(".app")
            && !name
                .chars()
                .any(|character| character.is_control() || matches!(character, '/' | ':')),
        "名称不能以点开头、包含 / 或 :，也无需填写 .app 后缀"
    );
    Ok(())
}

pub(crate) fn validate_bundle_id(identifier: &str) -> Result<()> {
    ensure!(!identifier.is_empty(), "请填写分身 ID");
    ensure!(
        identifier.len() <= 255
            && identifier.contains('.')
            && identifier.split('.').all(|part| {
                !part.is_empty()
                    && part
                        .bytes()
                        .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
                    && part
                        .as_bytes()
                        .first()
                        .is_some_and(u8::is_ascii_alphanumeric)
                    && part
                        .as_bytes()
                        .last()
                        .is_some_and(u8::is_ascii_alphanumeric)
            }),
        "ID 请使用点分隔的英文字母、数字或连字符，例如 local.jixue.wechat.work"
    );
    ensure!(
        !identifier.eq_ignore_ascii_case(WECHAT_ID),
        "分身 ID 不能与官方微信相同"
    );
    Ok(())
}

pub(crate) fn expand_user_path(path: &Path) -> Result<PathBuf> {
    match path.strip_prefix("~") {
        Ok(relative) => Ok(home_directory()?.join(relative)),
        Err(_) => Ok(path.to_owned()),
    }
}

fn validate_entry_directory(directory: &Path, root: &Path) -> Result<()> {
    ensure!(
        !directory.starts_with(root.join("versions")),
        "入口目录不能放进内部版本存储目录"
    );
    ensure!(
        !directory.components().any(|component| component
            .as_os_str()
            .to_string_lossy()
            .to_ascii_lowercase()
            .ends_with(".app")),
        "请选择应用包之外的文件夹作为入口目录"
    );
    Ok(())
}

fn managed_directory(path: &Path) -> Result<()> {
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(path)?;
    let metadata = fs::symlink_metadata(path)?;
    ensure!(
        metadata.is_dir() && !metadata.file_type().is_symlink(),
        "分身管理目录必须是真实目录：{}",
        path.display()
    );
    Ok(())
}

fn reject_special_file(path: &Path) -> Result<()> {
    match fs::symlink_metadata(path) {
        Ok(metadata) => ensure!(
            metadata.is_file() && !metadata.file_type().is_symlink(),
            "配置或锁文件不能是符号链接或特殊文件：{}",
            path.display()
        ),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(error.into()),
    }
    Ok(())
}

pub(crate) fn open_directory(path: &Path) -> Result<()> {
    ensure!(path.is_dir(), "目录不存在：{}", path.display());
    run(Command::new("/usr/bin/open").arg(path), "打开目录")
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::sync::{
        Mutex,
        atomic::{AtomicBool, Ordering as AtomicOrdering},
    };

    #[derive(Default)]
    struct TestPlatform {
        fail: AtomicBool,
        processes: Mutex<Vec<PathBuf>>,
        existing: Mutex<Option<String>>,
    }

    impl Platform for TestPlatform {
        fn prepare(&self, source: &Path, target: &Path, record: &CloneRecord) -> Result<()> {
            ensure!(!self.fail.load(AtomicOrdering::SeqCst), "模拟签名失败");
            fs::create_dir_all(target.join("Contents/MacOS"))?;
            fs::copy(
                source.join("Contents/Info.plist"),
                target.join("Contents/Info.plist"),
            )?;
            fs::copy(
                source.join("Contents/MacOS/WeChat"),
                target.join("Contents/MacOS/WeChat"),
            )?;
            rewrite_identity(target, record)
        }

        fn process_paths(&self) -> Result<Vec<PathBuf>> {
            Ok(self.processes.lock().unwrap().clone())
        }
        fn launch(&self, _: &Path) -> Result<()> {
            Ok(())
        }
        fn existing_identity(&self, _: &str) -> Result<Option<String>> {
            Ok(self.existing.lock().unwrap().clone())
        }
    }

    pub(crate) struct Fixture {
        _directory: tempfile::TempDir,
        source: PathBuf,
        manager: CloneManager,
        platform: Arc<TestPlatform>,
    }

    impl Fixture {
        pub(crate) fn new() -> Self {
            let directory = tempfile::tempdir().unwrap();
            let source = directory.path().join("原版 WeChat.app");
            let root = directory.path().join("管理目录");
            fs::create_dir_all(source.join("Contents/MacOS")).unwrap();
            fs::write(source.join("Contents/MacOS/WeChat"), b"test executable").unwrap();
            let platform = Arc::new(TestPlatform::default());
            let mut manager = CloneManager::new(root).unwrap();
            manager.platform = platform.clone();
            let fixture = Self {
                _directory: directory,
                source,
                manager,
                platform,
            };
            fixture.set_version("4.1.15", "100");
            fixture
                .manager
                .select_source(fixture.source.clone())
                .unwrap();
            fixture
        }

        pub(crate) fn manager(&self) -> CloneManager {
            self.manager.clone()
        }

        pub(crate) fn fail_preparation(&self) {
            self.platform.fail.store(true, AtomicOrdering::SeqCst);
        }

        fn set_version(&self, release: &str, build: &str) {
            let mut dictionary = plist::Dictionary::new();
            for (key, value) in [
                ("CFBundleIdentifier", WECHAT_ID),
                ("CFBundleExecutable", "WeChat"),
                ("CFBundleShortVersionString", release),
                ("CFBundleVersion", build),
            ] {
                dictionary.insert(key.into(), Value::String(value.into()));
            }
            dictionary.insert("CFBundleURLTypes".into(), Value::Array(Vec::new()));
            Value::Dictionary(dictionary)
                .to_file_xml(self.source.join("Contents/Info.plist"))
                .unwrap();
        }
    }

    #[test]
    fn creates_distinct_identities_without_modifying_source() {
        let fixture = Fixture::new();
        let original = fs::read(fixture.source.join("Contents/Info.plist")).unwrap();
        let first = fixture.manager.create(CreateOptions::default()).unwrap();
        let second = fixture.manager.create(CreateOptions::default()).unwrap();
        assert_eq!((first.slot, second.slot), (2, 3));
        assert_ne!(first.bundle_id, second.bundle_id);
        assert_eq!(
            fs::read(fixture.source.join("Contents/Info.plist")).unwrap(),
            original
        );
        assert_eq!(fixture.manager.snapshot().unwrap().clones.len(), 2);
        let value = Value::from_file(
            fixture
                .manager
                .bundle_path(&first)
                .join("Contents/Info.plist"),
        )
        .unwrap();
        assert!(
            !value
                .as_dictionary()
                .unwrap()
                .contains_key("CFBundleURLTypes")
        );
    }

    #[test]
    fn update_preserves_identity_shortcut_previous_bundle_and_external_data() {
        let fixture = Fixture::new();
        let first = fixture.manager.create(CreateOptions::default()).unwrap();
        let desktop = fixture._directory.path().join("Desktop");
        fs::create_dir(&desktop).unwrap();
        let shortcut = fixture.manager.shortcut(first.slot, &desktop).unwrap();
        let original_entry = fs::read_link(&shortcut).unwrap();
        let chat_data = fixture._directory.path().join("private-chat-data");
        fs::write(&chat_data, b"fake chat history").unwrap();
        fixture.set_version("4.1.15", "101");
        assert!(
            fixture
                .manager
                .snapshot()
                .unwrap()
                .clones
                .first()
                .unwrap()
                .update_available
        );
        fixture.manager.update(first.slot).unwrap();
        let current = fixture.manager.snapshot().unwrap().clones.remove(0).record;
        assert_eq!(current.bundle_id, first.bundle_id);
        assert_eq!(current.slot, first.slot);
        assert_ne!(current.generation, first.generation);
        assert_eq!(fs::read_link(&shortcut).unwrap(), original_entry);
        assert_eq!(
            shortcut.canonicalize().unwrap(),
            fixture.manager.bundle_path(&current)
        );
        assert!(fixture.manager.bundle_path(&first).is_dir());
        assert_eq!(fs::read(chat_data).unwrap(), b"fake chat history");
        assert_eq!(current.version.build, "101");
    }

    #[test]
    fn failed_build_keeps_current_version_and_entry() {
        let fixture = Fixture::new();
        let first = fixture.manager.create(CreateOptions::default()).unwrap();
        let entry = fixture.manager.apps_directory().join(first.filename());
        let previous_target = fs::read_link(&entry).unwrap();
        fixture.set_version("4.1.16", "102");
        fixture.platform.fail.store(true, AtomicOrdering::SeqCst);
        assert!(fixture.manager.update(first.slot).is_err());
        assert_eq!(fs::read_link(entry).unwrap(), previous_target);
        assert_eq!(
            fixture
                .manager
                .load()
                .unwrap()
                .clones
                .first()
                .unwrap()
                .generation,
            first.generation
        );
    }

    #[test]
    fn rejects_running_clone_and_downgrade() {
        let fixture = Fixture::new();
        let first = fixture.manager.create(CreateOptions::default()).unwrap();
        fixture.set_version("4.1.16", "102");
        fixture.platform.processes.lock().unwrap().push(
            fixture
                .manager
                .bundle_path(&first)
                .join("Contents/MacOS/WeChat"),
        );
        assert!(
            fixture
                .manager
                .update(first.slot)
                .unwrap_err()
                .to_string()
                .contains("退出")
        );
        fixture.platform.processes.lock().unwrap().clear();
        fixture.set_version("4.1.14", "99");
        assert!(
            fixture
                .manager
                .update(first.slot)
                .unwrap_err()
                .to_string()
                .contains("降级")
        );
    }

    #[test]
    fn repairs_entry_from_committed_settings_after_interrupted_switch() {
        let fixture = Fixture::new();
        let first = fixture.manager.create(CreateOptions::default()).unwrap();
        let mut settings = fixture.manager.load().unwrap();
        fixture.set_version("4.1.16", "102");
        let new = fixture.manager.build(&settings, first.clone()).unwrap();
        *settings.clones.first_mut().unwrap() = new.clone();
        fixture.manager.save(&settings).unwrap();
        let entry = fixture.manager.apps_directory().join(first.filename());
        assert_eq!(
            fs::read_link(&entry).unwrap(),
            fixture.manager.bundle_path(&first)
        );
        fixture.manager.snapshot().unwrap();
        assert_eq!(
            fs::read_link(entry).unwrap(),
            fixture.manager.bundle_path(&new)
        );
    }

    #[test]
    fn does_not_overwrite_foreign_shortcut() {
        let fixture = Fixture::new();
        let record = fixture.manager.create(CreateOptions::default()).unwrap();
        let desktop = fixture._directory.path().join("Desktop");
        fs::create_dir(&desktop).unwrap();
        let occupied = desktop.join(format!("{}.app", record.name()));
        fs::write(&occupied, b"keep this file").unwrap();
        assert!(fixture.manager.shortcut(record.slot, &desktop).is_err());
        assert_eq!(fs::read(occupied).unwrap(), b"keep this file");
    }

    #[test]
    fn invalid_settings_and_traversal_are_not_replaced() {
        let fixture = Fixture::new();
        let record = fixture.manager.create(CreateOptions::default()).unwrap();
        let path = fixture.manager.root.join("settings.json");
        let mut settings = fixture.manager.load().unwrap();
        settings.clones.first_mut().unwrap().generation = "build-../../outside".into();
        fixture.manager.save(&settings).unwrap();
        assert!(fixture.manager.snapshot().is_err());
        fs::write(&path, b"invalid json").unwrap();
        assert!(fixture.manager.create(CreateOptions::default()).is_err());
        assert_eq!(fs::read(path).unwrap(), b"invalid json");
        assert!(fixture.manager.bundle_path(&record).exists());
    }

    #[test]
    fn serializes_operations_across_manager_instances() {
        let fixture = Fixture::new();
        let _lock = fixture.manager.lock().unwrap();
        assert!(fixture.manager.create(CreateOptions::default()).is_err());
    }

    #[test]
    fn custom_identity_and_entry_are_persisted_across_update() {
        let fixture = Fixture::new();
        let directory = fixture._directory.path().join("自定义入口");
        fs::create_dir(&directory).unwrap();
        let record = fixture
            .manager
            .create(CreateOptions {
                name: Some("工作 微信".into()),
                bundle_id: Some("local.jixue.wechat.work".into()),
                entry_directory: Some(directory.clone()),
            })
            .unwrap();
        let entry = directory.join("工作 微信.app");
        assert!(entry.is_symlink());
        assert_eq!(record.name(), "工作 微信");
        assert_eq!(record.bundle_id, "local.jixue.wechat.work");
        let information = Value::from_file(
            fixture
                .manager
                .bundle_path(&record)
                .join("Contents/Info.plist"),
        )
        .unwrap();
        assert_eq!(
            information
                .as_dictionary()
                .unwrap()
                .get("CFBundleDisplayName")
                .unwrap()
                .as_string(),
            Some("工作 微信")
        );
        fixture.set_version("4.1.16", "102");
        fixture.manager.update(record.slot).unwrap();
        let current = fixture.manager.snapshot().unwrap().clones.remove(0);
        assert_eq!(current.record.name(), record.name());
        assert_eq!(current.record.bundle_id, record.bundle_id);
        assert_eq!(
            current.entry_path,
            directory.canonicalize().unwrap().join("工作 微信.app")
        );
        assert_eq!(entry.canonicalize().unwrap(), current.application_path);
        assert!(fixture.manager.bundle_path(&record).exists());
    }

    #[test]
    fn legacy_records_keep_their_original_entry_and_identity() {
        let fixture = Fixture::new();
        let mut settings = fixture.manager.load().unwrap();
        let legacy = CloneRecord {
            slot: 2,
            bundle_id: bundle_id(2),
            generation: String::new(),
            version: Version {
                release: "4.1.15".into(),
                build: "100".into(),
            },
            display_name: None,
            entry_directory: None,
        };
        let legacy = fixture.manager.build(&settings, legacy).unwrap();
        settings.clones.push(legacy.clone());
        fixture.manager.save(&settings).unwrap();
        fixture.manager.repair_entry(&legacy).unwrap();
        let bytes = fs::read(fixture.manager.root.join("settings.json")).unwrap();
        assert!(!String::from_utf8(bytes).unwrap().contains("display_name"));
        let entry = fixture.manager.apps_directory().join("WeChat-2.app");
        assert_eq!(
            fixture
                .manager
                .snapshot()
                .unwrap()
                .clones
                .first()
                .unwrap()
                .entry_path,
            entry
        );
        fixture.set_version("4.1.16", "102");
        fixture.manager.update(2).unwrap();
        let current = fixture.manager.snapshot().unwrap().clones.remove(0);
        assert_eq!(current.record.bundle_id, legacy.bundle_id);
        assert_eq!(current.entry_path, entry);
        assert!(current.record.display_name.is_none());
        assert_eq!(entry.canonicalize().unwrap(), current.application_path);
    }

    #[test]
    fn invalid_and_duplicate_identity_do_not_create_bundles() {
        let fixture = Fixture::new();
        for name in ["", "../escape", "工作/微信", "WeChat.app"] {
            assert!(
                fixture
                    .manager
                    .create(CreateOptions {
                        name: Some(name.into()),
                        ..Default::default()
                    })
                    .is_err()
            );
        }
        for identifier in ["", "work", "local..work", WECHAT_ID, "local.work/escape"] {
            assert!(
                fixture
                    .manager
                    .create(CreateOptions {
                        bundle_id: Some(identifier.into()),
                        ..Default::default()
                    })
                    .is_err()
            );
        }
        assert_eq!(
            fs::read_dir(fixture.manager.root.join("versions"))
                .unwrap()
                .count(),
            0
        );
        let first = fixture
            .manager
            .create(CreateOptions {
                bundle_id: Some("local.jixue.wechat.work".into()),
                ..Default::default()
            })
            .unwrap();
        assert!(
            fixture
                .manager
                .create(CreateOptions {
                    bundle_id: Some(first.bundle_id.to_ascii_uppercase()),
                    ..Default::default()
                })
                .unwrap_err()
                .to_string()
                .contains("已有分身")
        );
        *fixture.platform.existing.lock().unwrap() = Some("系统已存在同 ID 应用".into());
        assert!(
            fixture
                .manager
                .create(CreateOptions::default())
                .unwrap_err()
                .to_string()
                .contains("系统已存在")
        );
        assert_eq!(fixture.manager.load().unwrap().clones.len(), 1);
    }

    #[test]
    fn custom_entry_never_overwrites_foreign_files_or_source_bundle() {
        let fixture = Fixture::new();
        let folder = fixture._directory.path().join("Applications");
        fs::create_dir(&folder).unwrap();
        let occupied = folder.join("工作微信.app");
        fs::write(&occupied, b"keep me").unwrap();
        assert!(
            fixture
                .manager
                .create(CreateOptions {
                    name: Some("工作微信".into()),
                    entry_directory: Some(folder),
                    ..Default::default()
                })
                .is_err()
        );
        assert_eq!(fs::read(occupied).unwrap(), b"keep me");
        assert!(
            fixture
                .manager
                .create(CreateOptions {
                    entry_directory: Some(fixture.source.clone()),
                    ..Default::default()
                })
                .is_err()
        );
        assert!(
            fixture
                .manager
                .create(CreateOptions {
                    entry_directory: Some(fixture.manager.root.join("versions")),
                    ..Default::default()
                })
                .is_err()
        );
        assert!(fixture.manager.load().unwrap().clones.is_empty());
    }

    #[test]
    fn same_named_clones_have_independent_running_status() {
        let fixture = Fixture::new();
        let first_directory = fixture._directory.path().join("first");
        let second_directory = fixture._directory.path().join("second");
        fs::create_dir(&first_directory).unwrap();
        fs::create_dir(&second_directory).unwrap();
        let first = fixture
            .manager
            .create(CreateOptions {
                name: Some("微信分身".into()),
                entry_directory: Some(first_directory),
                ..Default::default()
            })
            .unwrap();
        let second = fixture
            .manager
            .create(CreateOptions {
                name: Some("微信分身".into()),
                entry_directory: Some(second_directory),
                ..Default::default()
            })
            .unwrap();
        fixture.platform.processes.lock().unwrap().push(
            fixture
                .manager
                .bundle_path(&first)
                .join("Contents/MacOS/WeChat"),
        );
        assert!(fixture.manager.running(&first).unwrap());
        assert!(!fixture.manager.running(&second).unwrap());
        fixture.set_version("4.1.16", "102");
        fixture.manager.update(second.slot).unwrap();
        assert!(fixture.manager.update(first.slot).is_err());
    }

    #[test]
    fn localized_names_follow_custom_display_name() {
        let fixture = Fixture::new();
        let record = fixture
            .manager
            .create(CreateOptions {
                name: Some("工作微信".into()),
                ..Default::default()
            })
            .unwrap();
        let target = fixture.manager.bundle_path(&record);
        let localization = target.join("Contents/Resources/zh-Hans.lproj");
        fs::create_dir_all(&localization).unwrap();
        let strings = localization.join("InfoPlist.strings");
        fs::write(&strings, "\"CFBundleDisplayName\" = \"微信\";\n\"CFBundleName\" = \"WeChat\";\n\"OtherKey\" = \"保留\";\n").unwrap();
        rewrite_identity(&target, &record).unwrap();
        let values = Value::from_file(strings).unwrap();
        assert_eq!(
            values
                .as_dictionary()
                .unwrap()
                .get("CFBundleDisplayName")
                .unwrap()
                .as_string(),
            Some("工作微信")
        );
        assert_eq!(
            values
                .as_dictionary()
                .unwrap()
                .get("OtherKey")
                .unwrap()
                .as_string(),
            Some("保留")
        );
    }

    #[test]
    fn compares_numeric_versions_and_builds() {
        let version = |release: &str, build: &str| Version {
            release: release.into(),
            build: build.into(),
        };
        assert_eq!(
            version("4.1.10", "1")
                .compare(&version("4.1.9", "99"))
                .unwrap(),
            Ordering::Greater
        );
        assert_eq!(
            version("4.1", "2").compare(&version("4.1.0", "2")).unwrap(),
            Ordering::Equal
        );
        assert_eq!(
            version("4.1.15", "101")
                .compare(&version("4.1.15", "100"))
                .unwrap(),
            Ordering::Greater
        );
        assert!(
            version("4.1.beta", "1")
                .compare(&version("4.1.15", "1"))
                .is_err()
        );
    }

    #[test]
    fn production_adapter_rejects_unsigned_source() {
        let fixture = Fixture::new();
        let directory = tempfile::tempdir().unwrap();
        let record = CloneRecord {
            slot: 2,
            bundle_id: bundle_id(2),
            generation: "build-test".into(),
            display_name: None,
            entry_directory: None,
            version: Version {
                release: "4.1.15".into(),
                build: "100".into(),
            },
        };
        let error = MacPlatform
            .prepare(
                &fixture.source,
                &directory.path().join("Clone.app"),
                &record,
            )
            .unwrap_err();
        assert!(format!("{error:#}").contains("验证官方微信签名"));
        assert!(!format!("{error:#}").contains("invalid requirement specification"));
        assert!(!directory.path().join("Clone.app").exists());
    }
}
