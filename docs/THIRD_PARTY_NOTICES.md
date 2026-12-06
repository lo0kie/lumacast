# 第三方软件声明

LumaCast 包含或随包分发以下第三方软件。各组件的版权与许可证归其各自作者所有。

## LumaCast

Copyright (c) 2026 LumaCast contributors

MIT License

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.

## 版本差异

- **LumaCast（完整版）**：随包分发 mpv，用作内置播放器。
- **LumaCast Lite**：不包含 mpv；用户可自行安装并通过播放器插件使用。

## 完整版内置播放器：mpv

- 版本：`mpv v0.42.0-248-g97f1d5071`
- 构建：`shinchiro/mpv-winbuild-cmake`，2026-12-04，x86_64
- 源码：[mpv-player/mpv](https://github.com/mpv-player/mpv)
- 构建源码：[shinchiro/mpv-winbuild-cmake](https://github.com/shinchiro/mpv-winbuild-cmake)
- 许可证：GPL-2.0-or-later，部分组件为 LGPL
- 仓库不保存 `mpv.exe`；构建脚本按固定 SHA256 从上述构建的 release 下载并校验。

仅完整版安装包包含 `mpv/` 目录及其中的 `Copyright`、`LICENSE.GPL` 与
`LICENSE.LGPL`。分发完整版时，需要同时提供与所分发二进制对应的源码，或
提供符合 GPL 要求的书面源码获取承诺。

## 浏览器接收页：hls.js

- 版本：`hls.js v1.7.4 (light build)`
- 源码：[video-dev/hls.js](https://github.com/video-dev/hls.js)
- 许可证：Apache-2.0

Copyright (c) 2017 Dailymotion (http://www.dailymotion.com)

Licensed under the Apache License, Version 2.0. You may obtain a copy of the
License at <https://www.apache.org/licenses/LICENSE-2.0>.

`src/remux/mp4-generator.js` 和 `src/demux/exp-golomb.ts` 的部分实现源自
video.js contrib-hls，版权归 Brightcove 所有：

Copyright (c) 2013-2015 Brightcove

## 主要前端与桌面依赖

| 组件                                                               | 用途           | 许可证            |
| ------------------------------------------------------------------ | -------------- | ----------------- |
| [Tauri](https://tauri.app/)                                        | 桌面壳与 IPC   | MIT 或 Apache-2.0 |
| [React](https://react.dev/)                                        | 界面运行时     | MIT               |
| [Radix UI](https://www.radix-ui.com/)                              | 无障碍交互原语 | MIT               |
| [CodeMirror](https://codemirror.net/)                              | 插件脚本编辑器 | MIT               |
| [OverlayScrollbars](https://kingsora.github.io/OverlayScrollbars/) | 悬浮滚动条     | MIT               |
| [i18next](https://www.i18next.com/) / react-i18next                | 国际化         | MIT               |
| [React Router](https://reactrouter.com/)                           | 页面路由       | MIT               |
| [Lucide](https://lucide.dev/)                                      | 图标           | ISC               |
| [Tailwind CSS](https://tailwindcss.com/)                           | 样式工具       | MIT               |
| [Vite](https://vite.dev/)                                          | 构建工具       | MIT               |
| [Vitest](https://vitest.dev/)                                      | 测试工具       | MIT               |

Rust 依赖的许可证信息可通过 `src-tauri/Cargo.lock` 与各 crate 的元数据
核对；前端依赖的许可证信息可通过 `pnpm licenses list` 核对。

## 完整许可证文本

- LumaCast 自身：安装包 `LICENSE`
- 本声明：安装包 `THIRD_PARTY_NOTICES.md`
- 完整版 mpv：安装包 `mpv/LICENSE.GPL`、`mpv/LICENSE.LGPL`、`mpv/Copyright`
- hls.js：安装包 `licenses/hls.js.txt`（仓库内为 `public/receiver-hls.LICENSE.txt`）
- 其他依赖：以各上游项目仓库中的许可证文件为准

如对许可证义务有疑问，请在进行商业分发前咨询专业法律意见。
