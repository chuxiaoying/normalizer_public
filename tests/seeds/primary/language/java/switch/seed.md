# switch 的标签与分支

**测试意图分类**　语言-Java-switch 的标签与分支

整数选择值命中哪个标签就取哪个返回值，全部未命中走默认分支。

## 原程序

```java
class SwitchMode {
    static int classify(int code) {
        switch (code) {
            case 1:
                return 10;
            case 2:
                return 20;
            default:
                return 0;
        }
    }
}
```

## 预处理结果

[旧种子的原程序与预处理对照](../../../../topics/control-flow/java-switch-branch.md)。本主例选取的正式入口是 `src/SwitchMode.java#SwitchMode.classify`。

[SwitchMode.java](original/src/SwitchMode.java)

## 预期 PERS

```yaml
schema: normalizer.pers/1
entry:
  function: src/SwitchMode.java#SwitchMode.classify
  returns: number
P:
  parameters:
    code:
      position: 0
      type: number
R: |-
  CASE
    WHEN code == 1 THEN 10
    WHEN code == 2 THEN 20
    ELSE 0
  END
```

[正式主用例](original/case.yaml) · [扩散规则](../../../../seed-tree.yaml)
