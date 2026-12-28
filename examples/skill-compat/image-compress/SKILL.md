---
name: image-compress
description: 压缩图片到指定大小。当用户想压缩图片、减小图片体积、把图片压到 1MB 以内时使用本 Skill。
version: 0.1.0
license: MIT
allowed-tools: Read Bash(magick:*)
---

# Image Compress

把图片压缩到用户指定的大小上限，保留原图，输出新文件。

## 步骤

1. 确认原图尺寸与目标大小上限。
2. 逐步降低质量/尺寸直到达标，保留原图。
3. 报告输出路径与压缩前后大小。
