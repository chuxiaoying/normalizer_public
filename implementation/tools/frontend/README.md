# TypeScript 的 CLI 适配

此处是正式 CLI 的语言适配，不是 AI 预处理工具。

- `standalone.mjs` 是 `module` 的降解器，由 `tools/cli/typescript.mjs` 调度。它检查严格 TypeScript，并按公开导出名读取同一文件中有函数体的声明或受支持的显式导出接收者方法。可运行的入口形态、单模块检查及导入限制见[CLI 参考](../../../usage/cli.md#当前实现限制)；共享内核负责 CASE 化简与定形。
- `typed-module.mjs` 共享 TypeScript 原始语法和类型检查；`module-tuple.mjs` 交付局部元组观察，`module-listener.mjs` 交付可见、未逃逸回调的实际派发。语言适配只返回统一 IR，不执行输入模块，也不启动引擎。CLI 把 IR 交给引擎求值和记录外部交互。
- `module-event.mjs` 与 `module-projection.mjs` 分别解析纯净 TypeScript 里的前端事件和属性观察，由场景适配器消费。
- `ir.mjs` 与 `local-directives.mjs` 提供这些入口共用的表达式和标记处理。

用户使用[统一 CLI](../../../usage/cli.md)，原始 JavaScript 的处理走[预处理 Skill](../../../usage/skills/normalizer-preprocess/SKILL.md)，不由此目录的脚本完成。
