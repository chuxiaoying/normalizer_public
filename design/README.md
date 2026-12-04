# Normalizer 设计

直接用浏览器打开交付的 **设计九章与种子树.html**。顶部选择「章节」「种子」或「实战」，左栏随栏目切换。收到同一路径的新版文件后，刷新已打开的标签页即可。

维护者更新设计或种子时，随改动重新导出并交付 HTML。仓库内生成入口是 `design/open.command`，默认输出到 `design/reader/设计九章与种子树.html`。生成依赖见[阅览器说明](reader/README.md)。

## 设计章节

各章是业务语义和归一化规则的裁决依据。多数章节在章末列代表性的细则；《AI救赎》把做法和示例放在对应的杂质类别中，交付条件集中在[交付前的准入](chapters/04-AI救赎.md#交付前的准入)。规则和示例不穷举；未列情形仍按章内主张和已确立的业务合同裁决。

- [符号执行](chapters/01-符号执行.md)
- [多重宇宙](chapters/02-多重宇宙.md)
- [数学化简](chapters/03-数学化简.md)
- [AI救赎](chapters/04-AI救赎.md)
- [关系代数](chapters/05-关系代数.md)
- [业务至上](chapters/06-业务至上.md)
- [PERS登场](chapters/07-PERS登场.md)
- [统一定形](chapters/08-统一定形.md)
- [场景归一](chapters/09-场景归一.md)

## 相关验收

在阅览器打开[种子树](../tests/seeds/seed-tree.yaml)，可沿分类查看测试意图、扩散规则与全部正式用例。[测试种子](../tests/seeds/README.md)在测试区，提供具体例证和派生验收，不另行定义规则。代码和工程职责请查[实现区](../implementation/README.md)，运行验收请查[测试区](../tests/README.md)。
