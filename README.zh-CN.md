![Skyward Recovery](assets/hero.jpg)

# Skyward for nuwa

[English](README.md) | 简体中文

Skyward 是使用 Rust 编写的 recovery，从零开始编写。

> 这个仓库把 Skyward 带到**小米 13 Pro**（代号 `nuwa`），基于上游
> [kirklin/skyward](https://github.com/kirklin/skyward) 0.5.2。移植与维护由
> **[xiuxiu391](https://github.com/xiuxiu391)** 负责。其它机型都由上游发布；
> 这里的版本由 `nuwa-v*` 的 tag 构建，只包含这一台手机的镜像。

<p align="center">
  <img src="docs/images/nuwa-home.png" width="30%" alt="首页">
  <img src="docs/images/nuwa-settings-security.png" width="30%" alt="设置页的安全部分">
</p>

这两张是这台手机自己的屏幕，从运行中的 recovery 里截下来的：重启之后 WLAN 不用人管就连上了，
以及那个记住锁屏密码的开关。后面的功能图片是这个项目自己的示意图。

## 这个移植多做了什么

### 记住锁屏密码

**设置 → 安全 → 记住锁屏密码。** 打开之后，打开用户自己文件用的那个锁屏密码会保存在
`/metadata/skyward/credential`，属主是 root，权限 `0600`，先写成新文件再改名就位。
下次开机时先拿它去试，页面什么都不问：data 分区打开，也不提示。手机已经不认的密码当场丢掉，
页面重新要一次，并说明保存的那个没用了。默认关闭，关掉开关就会删掉保存的内容。

### WLAN 自己起来，自己连上

WLAN 页面上的两个开关。**自动连接**在开机时打开 WLAN 并连接上次用过的网络。**记住密码**保存
连上过的网络的密码，连接时不用再调键盘；被热点拒绝的密码立刻删掉，而手动离开的网络会被记住，
下次开机不会背着人又连上去。

### 用内存顶替内部存储

分区被恢复出厂设置清空、还没有被任何系统建过、或者就是打不开的时候，刷机包没有地方放。
现在 recovery 会把手机内存的一部分挂到 `/sdcard`——可用内存的四分之三，不少于 8 GB，
是上限而不是预先占用——并在其中建好 `Download` 和 `Pictures/Screenshots`。内部存储又能写了，
于是无线传输、MTP 和文件管理都能把刷机包送进来，送进来就能刷。重启即清空，页面上也这么说。
data 正常的手机不会看到它。

### 这个移植自己的其它部分

- **无线传输**：同一网段用浏览器打开 `http://手机地址:8080/`，列目录、下载、拖放上传。
  下载页上的口令（8081）接收另一台手机输入的网址，`link.txt` 接收电脑留下的网址。
- **密钥程序由手机自己的分区描述启动**：`/vendor`、`/odm`、`/system_ext` 和
  `/system/etc/init/*.rc` 说密钥服务由哪些程序组成，recovery 按 init 的方式把它们启动起来；
  配置里对同类程序的写法让位于手机。换个系统版本，或者刷了移植 ROM，也还是对得上。
- **跨代密钥**：密钥是按哪个系统版本签发的，从已装系统自己的属性里读出来再照着写，
  所以比 recovery 构建时更新的系统写出的 data 也能打开。
- **触摸屏跟着屏幕一起唤醒**：先把面板置休眠、再用一帧黑画面唤醒，于是跟随着面板的那块触摸
  在 recovery 服务重启之后仍然应答。
- **被占用的分区直接摘下**，而不是让安装停下，日志会写 `came off the tree at once`。

## 在这台手机上看到过的

| | 状态 |
| --- | --- |
| 启动、界面、触摸、音量键、截图 | 已验证 |
| 打开 data 分区（密钥由 Android 17 写出） | 已验证 |
| 按分区自己的描述启动密钥程序 | 已验证（qseecomd / ssgtzd / keymint / hwservicemanager / gatekeeper / boot） |
| adb、fastbootd、MTP | 已验证 |
| 开机自动开 WLAN，用保存的密码连上，不调键盘 | 已验证：`joining 902-5G with the password kept`，随后 `the network on wlan0 reaches the internet` |
| 记住锁屏密码 | 开关本身、以及它按 `0600` 写到 `/metadata/skyward/credential` 的内容已验证；解锁之后那一段没能在本机看到，因为这台手机的 userdata 挂不上（见下） |
| 用内存顶替内部存储 | 已验证：`tmpfs 8.0G /sdcard`，以及 `adb push` 进 `Download/` |
| 安装、备份与恢复、双系统、在线更新 | 沿用上游，尚未在这台手机上试过 |

这台手机的 userdata 分区目前不是能挂载的文件系统——内核说 `F2FS-fs (dm-8): Magic Mismatch`，
挂载说 `Structure needs cleaning`——所以锁屏密码背后的那些文件，recovery 做什么都读不出来。
它周围的解密是好的：密钥服务起来了，硬件包裹的密钥取到了，分区也开了。因此「记住的密码被拿去试」
这一段的验证，靠的是驱动页面的那些测试，而不是这台手机；要修这个分区时，手机上就有
`/system/bin/fsck.f2fs`。

## 功能

### 双系统

![一台手机可以安装两个系统](slides/zh-CN/out/01-dual-boot.png)

![切换系统只改写两个分区](slides/zh-CN/out/02-dual-boot-partitions.png)

第二系统的安装包格式和启动过程见下文的[双系统的工作方式](#双系统的工作方式)。

### 解密

![用锁屏图案或密码解密 data 分区](slides/zh-CN/out/03-decrypt.png)

### 安装

![从三个来源安装四种安装包](slides/zh-CN/out/04-install.png)

刷机包的安装脚本可以使用 `7za` 和 `zstd`，支持刷入 super 镜像使用 zstd 压缩的第三方 ROM；`unzip -p` 边解压边输出镜像。安装脚本还可以使用 `avbctl` 关闭验证启动的校验，使用 `resetprop` 读取和设置属性。

分区镜像按内容识别：boot、init_boot、vendor_boot、recovery、dtbo、vbmeta 和整个 super 的镜像各自刷入对应的分区；包含 erofs、ext4 或 f2fs 文件系统的镜像可以刷入当前槽位在 super 中的任何一个逻辑分区，刷入前这个逻辑分区会调整为镜像的大小，和 fastbootd 的做法相同。内容无法识别的镜像按文件名刷入同名的分区，例如 `modem.img` 刷入 modem，这个分区必须在两个槽位各有一份，或者是 super 中的逻辑分区。sparse 格式的镜像在刷入时展开。系统更新尚未合并的时候，暂不刷入 super 和其中的逻辑分区。

### 在线更新

![系统和 Skyward 都能在线更新](slides/zh-CN/out/05-updates.png)

### 备份和恢复

![系统、应用、照片和 IMEI 都可以备份](slides/zh-CN/out/06-backup.png)

### 文件管理

![在 Skyward 中管理手机里的文件](slides/zh-CN/out/07-files.png)

### 终端

![手机上就能运行 root shell](slides/zh-CN/out/08-terminal.png)

### 连接电脑

![用数据线连接电脑，传文件和刷写分区](slides/zh-CN/out/09-computer.png)

### 清除数据

![每一项都写明会清除哪些内容](slides/zh-CN/out/10-wipe.png)

### 替换原厂 recovery

![系统发来的请求，Skyward 照常处理](slides/zh-CN/out/11-requests.png)

### 搜索

![输入拼音首字母，就能找到功能](slides/zh-CN/out/12-search.png)

### 高级

![系统出了问题，可以先在这里修复](slides/zh-CN/out/13-tools.png)

### 关于本机

![电池剩余容量和充电循环都能查看](slides/zh-CN/out/14-specs.png)

### 其他功能

- 重启到系统、recovery、fastboot、bootloader 和 EDL，切换启动槽位
- 浅色和深色模式
- 15 种语言：简体中文、繁體中文、English、Türkçe、Русский、Українська、Español、Português (Brasil)、Bahasa Indonesia、Tiếng Việt、Deutsch、Français、Italiano、Polski 和日本語。系统语言在这些语言之中时，Skyward 启动后使用系统语言，其他情况使用英文

### 没有系统时

![super 中没有系统，也能装回一个系统](slides/zh-CN/out/15-no-system.png)

## 支持的机型

| 机型 | 代号 | 测试的系统版本 |
| --- | --- | --- |
| 小米 13 Pro | `nuwa` | OS4.0.29.0.XEOCNXM（Android 17）；镜像构建在原厂 OS3.0.312.0.WMBCNXM 的 recovery 上 |
| 小米 17 Ultra | `nezha` | OS4.0.4.0.XPACNXM（Android 17） |
| 小米 13 Ultra | `ishtar` | OS3.0.308.0.WMACNXM（Android 16） |
| REDMI K60 Pro | `socrates` | OS4.0.0.24.XMKCNXM（Android 17） |
| 小米 15 Pro | `haotian` | OS3.0.309.0.WOBCNXM（Android 16） |

其它机型由上游构建，列在[上游的 README](https://github.com/kirklin/skyward/blob/main/README.zh-CN.md#支持的机型) 里；
上游还没有在真机上试过的那些，在[上游的 🚧 表格](https://github.com/kirklin/skyward/blob/main/README.zh-CN.md#-施工中)里。

## 安装 Skyward

Skyward 需要已解锁的 bootloader。从 [Releases](https://github.com/pubglite55/skyward-for-nuwa/releases)
下载 zip，文件名由机型和构建所用的原厂版本组成，例如 `skyward-nuwa-v2.1-OS3.0.312.0.WMBCNXM`。
使用 `SHA256SUMS.txt` 核对并解压之后，在手机处于 fastboot 模式的时候，把其中的镜像刷入**两个**
槽位的 recovery 分区：

```sh
unzip skyward-nuwa-v2.1-OS3.0.312.0.WMBCNXM.zip
fastboot flash recovery_a skyward-nuwa-v2.1-OS3.0.312.0.WMBCNXM.img
fastboot flash recovery_b skyward-nuwa-v2.1-OS3.0.312.0.WMBCNXM.img
fastboot reboot recovery
```

两个槽位都要刷，因为系统更新会切换槽位，而原厂更新会改写它启动时的那个 recovery 分区。

之后连接 WLAN，就可以在“设置”的“Skyward 更新”页面更新到最新版本，也可以在 Skyward 自己的“安装”页面安装解压出来的新版镜像。打开 **自动重新刷入 Skyward** 之后，系统更新或者刷机包覆盖 recovery 分区的时候，Skyward 会重新刷回这些分区。

刷 recovery 不影响系统，OTA 照常可用；刷回原厂镜像就回到原厂 recovery。

Skyward 中的 adb 是 root shell，手机上无需授权：手机处于 recovery 的时候，任何人拿到手机和数据线都能访问其中的存储。

## 出问题的时候

**data 分区一直打不开。** 密钥是用一个代次更晚的版本签发的，而安全世界不给自己续这种密钥；日志里会写 `generation N`。recovery 会读已装系统的属性并照着写，所以出现这一条通常说明系统属性和分区里的数据对不上，比如刷了系统却没有清数据。

**分区是空的，什么都打不开。** recovery 会用内存顶替内部存储；先装一个系统。系统启动之后会自己把 data 建起来。

**格式化 data 只做到一半。** 这里是有意为之：清空分区、丢掉旧密钥、建好文件系统，密钥留给下次启动的系统去建，因为这台手机的安全世界不接受 recovery 代它生成密钥。刷一个系统进去，启动一次，data 就建好了。

**它来要密码。** 用户自己的文件在锁屏密码后面，密码就是开机用的那个。分区本身不用密码也能开——除非打开了“记住锁屏密码”，并且保存的那个还有效。

**系统更新之后 Skyward 没了。** 在“设置”里打开 **自动重新刷入 Skyward**，或者把镜像重新刷进两个槽位；原厂 OTA 会改写它启动时的那个 recovery 分区。

**什么都启动不了，但手机没事。** 长按电源键和音量加进入 recovery，或者电源键和音量减进入 fastboot。super 里没有系统时，Skyward 仍然带着屏幕、按键、adb 和 fastbootd 启动——足够装一个系统。

**刷机包因为分区被占用而停下。** 现在不会了：recovery 自己的密钥、触摸和 WLAN 程序占着的分区，会在写入之前从挂载树上摘下，日志写 `came off the tree at once`。

## 双系统的工作方式

Skyward 可以在手机自身分区中的系统旁边安装第二系统，主系统是 HyperOS 或者第三方 ROM 都可以，并在首页的“双系统”中切换。第二系统的根文件系统是 data 分区中的一个文件，文件系统不能移动或删除它，Skyward 直接通过分区读写其中的内容；两个系统的启动镜像保存在另一个这样的文件中。切换系统只改写下次启动槽位的 boot 和 init_boot 分区，每一步都先记录在 /metadata 中，切换过程中断电的话，Skyward 下次启动时会完成这次切换。vendor_boot、dtbo、recovery、vbmeta、固件和 super 都保持不变，第二系统使用主系统的 vendor_boot 和 dtbo 启动。

其他操作写入启动分区之前，Skyward 会先把主系统的启动镜像写回：安装、切换启动槽位、fastboot、恢复出厂设置，以及备份或恢复启动分区。系统更新尚未合并的时候，暂不切换到第二系统；备份 data 分区的时候不包含第二系统。

第二系统的安装包是 zip 文件，和其他安装包一样在“安装”页面安装：

| 文件 | 内容 |
| --- | --- |
| `system.toml` | `id`、`name`、`version` 和 `filesystem`；`init` 是根文件系统中第一个运行的程序，默认为 `/sbin/init`；`minimum` 是根文件系统至少需要的空间，单位为字节 |
| `boot.img` | bootloader 启动的内核 |
| `rootfs.img` | 根文件系统的镜像，格式为 `filesystem` 指定的文件系统 |
| `init_boot.img` | 只有自带第一阶段 ramdisk 的系统需要 |

没有自带 init_boot 镜像的系统，从 Skyward 生成的 init_boot 镜像启动。其中的程序按照主系统第一阶段的方式加载第一阶段的内核模块，包括模块之间的软依赖和内核命令行中给模块的参数，然后在 data 分区中找到根文件系统，挂载之后运行其中的 `init`。启动过程中出现任何错误，这个程序都会进入 Skyward，和主系统启动失败时进入 recovery 一样：它在 misc 中留下原因，把当前槽位 recovery 分区中的 ramdisk 按照 bootloader 启动 recovery 时内核解包的方式解包到自己的 ramdisk 上，然后交给 Skyward 的第一个程序运行，所以无论 bootloader 怎样处理重启，都能进入 Skyward。Skyward 显示原因；用户在“双系统”中切换之前，下次启动的仍是第二系统。启动长时间没有进展时，这个程序改为重启到 recovery；交给第二系统之前手机重启的话，下次启动时它会在 misc 中看到同样的请求，先进入 Skyward。两种方式都无法进入 Skyward 时，手机停留在出错的地方，不会反复启动同一个系统。自带第一阶段 ramdisk 的系统可以运行 Skyward 放在 `/skyward/map` 的程序，它把根文件系统映射为块设备，并输出设备节点的路径。每次切换到第二系统，Skyward 都用自己带的程序写入第二系统的 init_boot 镜像，所以更新 Skyward 以后，第二系统也用新的程序启动。

正在运行的系统也可以请求切换：在 misc 中写入 `boot-recovery` 和 `--switch_system=installed`，或者 `--switch_system=` 加上第二系统的 `id`，然后重启到 recovery。bootloader 仍然启动这个槽位的话（小米 13 Ultra 连着 USB 线时可能这样），Skyward 的程序会在下次启动时在 misc 中看到这个请求，先进入 Skyward。

## 构建

Skyward 使用 `rust-toolchain.toml` 指定版本的 Rust 和它的 `aarch64-linux-android` 目标、Android NDK r29 和 [cargo-ndk](https://github.com/bbqsrc/cargo-ndk) 构建。recovery 服务针对手机构建，打包工具针对电脑构建：

```sh
cargo ndk -t arm64-v8a --platform 30 build --release -p skyward
cargo build --release -p skyward-pack
```

第二系统启动时运行的第一个程序在任何动态库可用之前运行，因此构建为静态程序：

```sh
RUSTFLAGS="-C target-feature=+crt-static" cargo ndk -t arm64-v8a --platform 30 build --release -p skyward-system-init --target-dir target/system-init
```

打包工具从小米服务器上这个版本的完整更新包中取出原厂 recovery 分区，只读取这个分区所在的部分，并且按照设备配置文件核对 SHA-256：

```sh
target/release/skyward-pack stock --config devices/nuwa.toml --out target/stock/nuwa/recovery.img
```

然后在它的基础上构建镜像：

```sh
target/release/skyward-pack recovery \
  --stock target/stock/nuwa/recovery.img \
  --binary target/aarch64-linux-android/release/skyward \
  --system-init target/system-init/aarch64-linux-android/release/system-init \
  --config devices/nuwa.toml \
  --font resources/fonts/MiSansVF.ttf \
  --mono resources/fonts/KirkMono-Regular.ttf \
  --mono-license resources/fonts/KirkMono-OFL.txt \
  --out target/skyward-nuwa.img
```

测试和代码检查在电脑上运行；只在手机上运行的代码按照手机目标检查：

```sh
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo ndk -t arm64-v8a --platform 30 clippy --workspace --all-targets -- -D warnings
```

名称以 `on_the_phone` 开头的测试会创建文件系统、挂载分区、设置加密密钥，这些操作只有手机能够完成。把一台已经进入 Skyward、数据分区已经打开的手机通过 adb 连接到电脑，`cargo ndk` 会把每个测试程序推送到手机上运行，测试逐个执行：

```sh
cargo ndk -t arm64-v8a --platform 30 test -p skyward -p skyward-block -p skyward-files -p skyward-install -p skyward-mtp -p skyward-vab on_the_phone -- --test-threads=1
```

`skyward-preview` 无需手机，在电脑上把页面绘制成 PNG 文件：每个页面完整绘制成长截图的样子，覆盖它可能处于的各种状态，另外还有触摸和动画过程中某些时刻的屏幕。`--lang` 按照地区代码选择语言，例如 `en` 或者 `zh-TW`：

```sh
cargo run --release -p skyward-preview -- target/preview --lang en
```

### 发版

在这个仓库的 `main` 上打一个 `nuwa-v…` 的 tag，就会单独构建 nuwa 的镜像并发布，见
`.github/workflows/release-nuwa.yml`；构建出的版本就是 tag 里写的版本，于是 Skyward 自己的
更新检查是拿同一个口径在比：

```sh
git tag nuwa-v2.1
git push fork nuwa-v2.1
```

### 翻译

每种语言的文字是 `crates/skyward-ui/locales` 里的一个文件，以地区代码命名，例如 `tr.toml`、`pt-BR.toml`。`en.toml` 是参照文件，每条文字上方的注释说明它显示在哪里。构建时会读取全部文件，缺少某条文字，或者花括号里的名称和英文不一致，构建就会停止。

修正翻译时，直接修改对应语言文件里的文字。用 `skyward-preview --lang` 把页面按这种语言绘制出来检查效果：每绘制完一个页面，它会列出这个页面上显示不下的文字：`cut short in` 是以省略号结尾的文字，`set at 80% in` 是为了放进按键、按钮或滑动条而缩小了字号的文字，`past the edge in` 是超出屏幕的文字，`overlap in` 是互相重叠的两段文字。

## 许可证

[GPL-3.0-or-later](LICENSE)

Skyward 版权归 Kirk Lin 所有（2026）。移植到小米 13 Pro（`nuwa`）以及后续维护由
[xiuxiu391](https://github.com/xiuxiu391) 完成（2026），同样以本许可证发布。
