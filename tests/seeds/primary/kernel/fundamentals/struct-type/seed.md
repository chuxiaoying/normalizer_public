# 结构体类型

**测试意图分类**　内核-基础-结构体类型

返回一份有多个字段的记录。各字段沿自己的计算取值，也可以共用同一个中间结果。

## 原程序

```java
class Summary {
    int raised;
    int selected;
    int delta;

    Summary(int raised, int selected, int delta) {
        this.raised = raised;
        this.selected = selected;
        this.delta = delta;
    }
}

class SummaryRequest {
    int value;
    int limit;
    int fallback;
}

class Calculator {
    static Summary summarize(SummaryRequest request) {
        int raised = request.value + 1;
        int selected = raised > request.limit ? raised : request.fallback;
        int delta = selected - raised;
        return new Summary(raised, selected, delta);
    }
}
```

## 预处理结果

[旧种子的原程序与预处理对照](../../../../topics/objects-and-types/java-static-object.md)。本主例选取的正式入口是 `src/Calculator.java#Calculator.summarize`。

[Calculator.java](original/src/Calculator.java)

## 预期 PERS

```yaml
schema: normalizer.pers/1
types:
  SummaryRequest:
    fields:
      value: number
      limit: number
      fallback: number
  Summary:
    fields:
      raised: number
      selected: number
      delta: number
entry:
  function: src/Calculator.java#Calculator.summarize
  returns: Summary
P:
  parameters:
    request:
      position: 0
      type: SummaryRequest
R: |-
  {
    raised: 1 + request.value,
    selected: CASE
      WHEN request.limit < 1 + request.value THEN 1 + request.value
      ELSE request.fallback
    END,
    delta: CASE
      WHEN request.limit < 1 + request.value THEN 0
      ELSE request.fallback - (1 + request.value)
    END
  }
```

[正式主用例](original/case.yaml) · [扩散规则](../../../../seed-tree.yaml)
