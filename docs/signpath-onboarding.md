# SignPath Foundation 免费代码签名：申请到跑通

一句话结论：**SignPath Foundation 不给你证书文件**。证书签发给 SignPath Foundation 自己，私钥存在他们的
HSM 里；你拿到的是 SignPath.io 上的一个项目 + 签名策略，在 CI 里把产物交给他们签，签名后的 exe
在 Windows 属性页里显示"数字签名者：SignPath Foundation"。

---

## 0. 先自查：够不够格

申请表单里有 "Reputation" 一栏，会看项目是否"被广泛使用或值得信任"（媒体、博客、下载量、GitHub insights、
社区讨论都算）。一个刚推上去、0 star 的仓库大概率会被搁置。所以顺序建议是：

1. 仓库先公开、有像样的 README、有至少一个 Release（本项目 0.0.1 已经够用）
2. 积累几天/几周的真实下载与 star
3. 再提交申请

硬性条件（来自 [SignPath Foundation 条款](https://signpath.org/terms.html)）：

- 全部组件使用 **OSI 认可的开源许可**，且无商业双授权 —— 也就是说仓库里必须有 `LICENSE` 文件
- **不能有非开源/私有组件**；上游 OSS 的未签名二进制（比如 `mpv.exe`、DLL）**可以**打进签名包里，但不能用你的证书签它们
- 项目在维护中、**已发布**成要签的形态
- 必须有**下载页**，并在页面明确写着使用了 SignPath Foundation 签名
- 必须发布 **Code signing policy**（已写好：`docs/code-signing-policy.md`，可直接贴进 README 或发布页）
- 团队所有成员对 SignPath 和源码仓库都开 **MFA**
- 每次签名请求需要**人工审批**
- 产物必须设好并强制 **ProductName / ProductVersion 元数据**（本项目 `tools/set-exe-version.ps1` 已经在做）

## 1. 提交申请

打开 <https://signpath.org/apply.html>，需要准备的内容：

| 字段 | 本项目填法 |
|---|---|
| Project Name | `orangeWallpaper`（要能被 Google 搜到） |
| Repository URL | 你的 GitHub 仓库地址 |
| Homepage URL | 仓库页，或独立站 |
| Download URL | Releases 页面 —— **页面上要写明"使用 SignPath Foundation 进行代码签名"** |
| Privacy Policy URL | 收数据才需要；本项目不收，但建议仍给 `docs/code-signing-policy.md` 里的隐私段落链接 |
| Tagline | 一句话，如 "Zero-dependency Rust video wallpaper for Windows" |
| Description | 一段话，说明用途即可，别列版本特性 |
| Reputation | star 数、下载量、帖子/视频、GitHub insights 截图链接 |
| Maintainer Type | Individual maintainer(s) |
| Build System | GitHub Actions |

提交后等邮件。通过后会收到 SignPath.io 的组织邀请。

## 2. 开通 SignPath.io（通过后大约 30 分钟）

1. 接受邀请、登录 <https://app.signpath.io>，开启 MFA（强制）
2. 安装 **SignPath GitHub App** 到你的仓库（Origin Verification 靠它）
3. 建 Project，slug 用 `orange-wallpaper`（要和 workflow 里一致）
4. Trusted Build System 添加 `GitHub Actions`
5. 建 Signing Policy：`release-signing`，勾 **Use approval process**，Approvers 选自己（单人项目允许自批）
6. 选证书：用 Foundation 提供的那张（不需要自己上传）

## 3. 配置 Artifact Configuration

GitHub 的 `upload-artifact` 会把目录打成 zip，所以根节点用 `<zip-file>`。对应 workflow 里的
`sign1` / `sign2` 两个目录：

```xml
<artifact-configuration xmlns="http://signpath.io/artifact-configuration/v1">
  <zip-file>
    <directory path="*">
      <file path="*.exe">
        <authenticode-sign/>
      </file>
    </directory>
  </zip-file>
</artifact-configuration>
```

这条规则会签 zip 里任意目录下的所有 `.exe`，正好覆盖 `orangeWallpaper.exe` 和 `orangeWallpaper-0.0.1-setup.exe`。

## 4. 拿 API Token，填仓库设置

- SignPath.io → 用户设置 → **API tokens** → 新建，权限最小化（只需要提交签名请求）
- GitHub 仓库 → Settings → Secrets and variables → Actions：
  - Secret `SIGNPATH_API_TOKEN`
  - Variable `SIGNPATH_ORGANIZATION_ID`（SignPath 组织设置页里的 ID）
  - Variable `MPV_URL` / `MPV_SHA256`（CI 下 mpv 用，`mpv.exe` 123 MB 进不了 git）

## 5. 跑流水线

`.github/workflows/release.yml` 已经写好了，打 tag 触发：

```bash
git tag v0.0.1 && git push origin v0.0.1
```

流程是：编译 → 写图标/版本资源 → **签 `orangeWallpaper.exe`（第 1 次审批）** → 打包安装程序与绿色版 →
**签 `setup.exe`（第 2 次审批）** → 重算 SHA256 → 发 Release。

为什么签两次：签名一旦写进文件就没法再改文件内容，安装包里装着 exe，所以必须先签内层 exe 再打包、
打包完再签外层安装包。这是所有做嵌套发布的项目的通例。

## 6. 已知限制

- 发布者显示的是 **SignPath Foundation**，不是你的名字 —— 这是免费方案的代价
- SmartScreen 信誉仍要积累：签名能保证"未被篡改 + 来源可验证"，但新发布者第一次仍可能弹蓝色提示
- 不能签别人的软件；不能签含破解/侦察类功能的程序（本项目无关）
- 私有仓库不适用（需项目公开）
- 违反条款的后果是**追溯吊销**证书，已发出的历史版本签名会一起失效

## 7. 备选方案（如果 Foundation 不批）

| 方案 | 成本 | 说明 |
|---|---|---|
| Certum Open Source Code Signing | €49 起 | 发给个人，属性页显示 "Open Source Developer, 你的名字"；仅限开源项目 |
| 普通 OV 代码签名证书 | $99–400/年 | 2023-06 起 CA/B 要求私钥在硬件令牌/HSM，**不再发 pfx** |
| Azure Trusted Signing | ~$10/月 | 微软托管，CI 集成友好，个人有资质门槛 |
| 自签名 | 0 | `tools\sign.ps1 -TestCert`，只在本机可信 |
