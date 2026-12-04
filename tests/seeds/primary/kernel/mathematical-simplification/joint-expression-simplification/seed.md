# 表达式化简

**测试意图分类**　内核-数学化简-表达式化简

两条等式共同确定整数解，命中后返回式中的相消项应当消去，只留下真正影响结果的值。

## 输入原始代码

```java
class Adjustment {
    static int adjust(int base, int x, int y, boolean preferred) {
        long sum = (long) x + y;
        long difference = (long) x - y;
        boolean eligible = sum <= 10 && sum >= 10 && difference == 2;

        if ((eligible && preferred) || (eligible && !preferred)) {
            return (base + x) - x;
        }
        return 0;
    }
}
```

## 预处理结果

原样交付。

## 预期 PERS

```yaml
schema: normalizer.pers/1

entry:
  function: src/Adjustment.java#Adjustment.adjust
  returns: number

P:
  parameters:
    base:
      position: 0
      type: number
    x:
      position: 1
      type: number
    y:
      position: 2
      type: number
    preferred:
      position: 3
      type: bool

R: |-
  CASE
    WHEN x == 6 AND y == 4 THEN base
    ELSE 0
  END
```

[正式主用例](original/case.yaml) · [扩散规则](../../../../seed-tree.yaml)
