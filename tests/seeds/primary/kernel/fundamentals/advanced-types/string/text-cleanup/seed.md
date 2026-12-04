# 文本清理与缺省选择

**测试意图分类**　内核-基础-高级原生类型-字符串-文本清理与缺省选择

先裁掉文本两端的空白，再决定是否使用备用标签；保留输入允许为空的约定。

## 原程序

```java
import org.apache.commons.lang3.StringUtils;

class LabelService {
    String normalizeLabel(String raw, String fallback) {
        return StringUtils.defaultIfBlank(
            StringUtils.trim(raw),
            fallback
        );
    }
}
```

## 预处理结果

[旧种子的原程序与预处理对照](../../../../../../topics/external-boundaries/java-external-library.md)。本主例选取的正式入口是 `src/LabelService.java#Beans.ENTRY.normalizeLabel`。

[LabelService.java](original/src/LabelService.java)

## 预期 PERS

```yaml
schema: normalizer.pers/1
entry:
  function: src/LabelService.java#Beans.ENTRY.normalizeLabel
  returns: text
P:
  parameters:
    raw:
      position: 0
      type: text?
    fallback:
      position: 1
      type: text
R: N.defaultIfBlank(N.trim(raw), fallback)
```

[正式主用例](original/case.yaml) · [扩散规则](../../../../../../seed-tree.yaml)
