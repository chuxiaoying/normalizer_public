# 映射的键与缺省值

**测试意图分类**　内核-集合类型-映射的键与缺省值

键存在时取已存的值，即使它是空值；只有键不存在才用备用标题。

## 原程序

```java
import java.util.HashMap;
class Caption {
    static String select(boolean cleared, String fallback) {
        HashMap<String,String> captions = new HashMap<>();
        if (cleared) captions.put("main", null);
        return captions.getOrDefault("main", fallback);
    }
}
```

## 预处理结果

[旧种子的原程序与预处理对照](../../../../topics/collections/java-map-present-null.md)。本主例选取的正式入口是 `src/Caption.java#Caption.select`。

[Caption.java](original/src/Caption.java)

## 预期 PERS

```yaml
schema: normalizer.pers/1
entry:
  function: src/Caption.java#Caption.select
  returns: text?
P:
  parameters:
    cleared:
      position: 0
      type: bool
    fallback:
      position: 1
      type: text
R: CASE WHEN cleared THEN null ELSE fallback END
```

[正式主用例](original/case.yaml) · [扩散规则](../../../../seed-tree.yaml)
