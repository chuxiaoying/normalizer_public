# TypeScript 的 CLI 适配

此处是正式 CLI 的语言适配，不是 AI 预处理工具。

- `standalone.mjs` 是 `module` 的降解器，由 `tools/cli/typescript.mjs` 调度。它检查严格 TypeScript，并按公开导出名读取同一文件中有函数体的声明或受支持的显式导出接收者方法。可运行的入口形态、单模块检查及导入限制见[CLI 参考](../../../usage/cli.md#当前实现限制)；共享内核负责 CASE 化简与定形。
- `typed-module.mjs` 共享 TypeScript 原始语法和类型检查；`module-tuple.mjs` 交付局部元组观察，`module-listener.mjs` 交付可见、未逃逸回调的实际派发。语言适配只返回统一 IR，不执行输入模块，也不启动引擎。CLI 把 IR 交给引擎求值和记录外部交互。
- `module-event.mjs` 与 `module-projection.mjs` 分别解析纯净 TypeScript 里的前端事件和属性观察，由场景适配器消费。
- `source-syntax.mjs` 提供共用的源码表达式读法，`local-directives.mjs` 识别标记；统一 IR 合同不在这两个文件定义。修改降解规则须遵循[三模块开发规范](../../docs/architecture-three-modules.md)。

单模块可降解已检查的局部数据记录、显式默认实参、固定数值元组展开和局部零实参箭头函数。前端场景的外部任务启动与等待各自交付 IR 指令；多个等待可以引用同一已绑定任务。局部数据记录不因此获得类的名义身份。这些是当前适配范围，不意味着支持动态键、任意原型操作、逃逸闭包或任意 Promise 组合。

用户使用[统一 CLI](../../../usage/cli.md)，原始 JavaScript 的处理走[预处理 Skill](../../../usage/skills/normalizer-preprocess/SKILL.md)，不由此目录的脚本完成。
