# EnvMaster · 环境变量大师

> macOS · Tauri + Rust · React + TypeScript

## 1. 产品目标

在一个图形界面维护当前 macOS 用户的常用环境变量，以及按项目或运行场景切换的变量分组。项目从进程环境读取配置。

## 2. 功能范围

- 侧栏固定显示全局变量，下面列出用户创建的分组。每个分组右侧的更多菜单提供重命名和删除。
- 全局与各分组均支持添加、搜索、查看、编辑和删除变量。列表默认隐藏变量值。
- 启用全局终端加载后，新开的交互式 zsh 会加载全局变量，终端启动的程序继承这些值。管理器在 zsh 配置中写入加载入口。
- 分组可从应用内打开专用终端，也可复制启动命令到已有 zsh。该会话继承父终端的环境，并覆盖同名变量。
- 变量数据存于当前用户的 `~/.envmaster`。旧版明文项目在首次使用时迁移为分组。

## 3. 设计令牌（App.css）

界面参考 [DESIGN-figma.md](./DESIGN-figma.md)。白色主背景、柔灰功能区和黑色主按钮构成基础配色。分组终端使用淡紫色区块，绿色用于表示终端加载已启用。

| 令牌 | 值 | 用途 |
|------|----|------|
| `--canvas` | `#ffffff` | 主背景、选中的侧栏项 |
| `--canvas-soft` | `#f7f7f5` | 侧栏、变量名、表单背景 |
| `--primary` | `#000000` | 正文、主按钮、键盘焦点轮廓 |
| `--on-primary` | `#ffffff` | 主按钮文字 |
| `--muted` | `#60605c` | 辅助文字 |
| `--hairline` | `#e6e6e6` | 分隔线、边框 |
| `--surface-hover` | `#ededeb` | 侧栏交互背景 |
| `--group-surface` | `#f4effc` | 分组终端卡片背景 |
| `--group-border` | `#e6dbfa` | 分组终端卡片边框 |
| `--success` | `#1ea64a` | 终端加载已启用的状态点 |
| `--danger-text` | `#8c2626` | 删除操作和错误提示文字 |
| `--font` | Inter / SF Pro / system-ui | 界面字体 |
| `--mono` | SF Mono / ui-monospace | 变量名和变量值字体 |
| `--drag-h` | `38px` | 标题栏拖拽区高度 |

### 拖拽方案

窗口顶部保留一条贯穿两栏的 38 px 拖动区域，由 Tauri 的 `data-tauri-drag-region` 和 `core:window:allow-start-dragging` 处理。输入框和按钮位于标题栏下方。

---

## 4. 图标规格

| 文件 | 尺寸 | 用途 |
|------|------|------|
| `icon.icns` | 多尺寸复合 | macOS 应用图标 |
| `icon.ico` | 16/32/48/256 | Windows（备用） |
| `icon.png` | 1024×1024 | 高分辨率主图 |
| `128x128.png` | 128×128 | Tauri bundle |
| `128x128@2x.png` | 256×256 | Retina |
| `32x32.png` | 32×32 | 小尺寸 |

页面和应用图标共用 `public/logo.svg` 的黑色圆角方块和浅绿色钥匙孔。生成应用图标时，在图案周围保留 macOS 822/1024 安全区所需的透明边距。

---

## 5. 开发环境

```bash
# 安装依赖
npm install

# 启动开发模式（Rust + Vite 热更新）
npm run tauri dev

# 构建发布包
npm run tauri build
```

**依赖版本要求**

| 工具 | 最低版本 | 说明 |
|------|---------|------|
| Rust | 1.92+ | Tauri 2.13 和文件锁 API |
| Node | 20.19+ 或 22.12+ | — |
| macOS | 12+ | WebKit 拖拽 API 要求 |

**网络代理**（中国大陆环境）：`~/.cargo/config.toml` 中配置 rsproxy sparse 索引，使用 `sparse+https://rsproxy.cn/index/`，不要用 git 索引（已下线）。

---
