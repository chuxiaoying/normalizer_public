# Hello World：Java 静态函数

## 设计意图

取最小闭合静态入口，区分源码整数 token 与无界业务加法。已知常量先求值，入口参数仍保持符号；改变常量一与二应改变 R，不改变入口参数定义。

## 输入原始代码

这是最小的 Java 静态函数案例。函数只读取一个 `int` 参数并返回加一后的值，没有状态写入、外部边界调用、环境读取或异常路径。

```java
class HelloWorld {
    static int addOne(int value) {
        return value + 1;
    }
}
```

## AI 预处理结果

**原样通过。** 入口只读取参数并执行一次整数加法。

## 归一化最终结果

```yaml
schema: normalizer.pers/1

entry:
  function: src/HelloWorld.java#HelloWorld.addOne
  returns: number

P:
  parameters:
    value:
      position: 0
      type: number

R: value + 1
```

本例只观察参数 `value` 和返回值 `value + 1`。

**PERS 验收要点**

- 用无固定大小上限的业务 `number` 统一数值计算，让业务规则摆脱宿主语言的位宽与回绕。
- 最终产物应自行交代“正在解释哪个入口、值从哪里来”，不依赖读者从命令或源码猜测符号含义。
- 结构只承载本例实际存在的信息，纯计算的结果无需被空分区包围。

[第七章的对应原例](../../../../design/chapters/07-PERS登场.md)：第七章的双参加法入口直接验收原例：只有 P 和 R，不凭空补 E 或 S。

## 交付边界：Maven 清单与父 POM

[第四章的零包依赖](../../../../design/chapters/04-AI救赎.md#零包依赖)不只检查项目直接依赖。对相同的 `addOne`，在 profile、依赖管理、构建插件或本地父 POM 声明依赖，都应拒绝交付，不因入口没有调用而放行。父 POM 可以是交付目录内坐标相符且无依赖的文件，此时入口和 PERS 不变；找不到父 POM、坐标不符或要求回仓库取父 POM 时，不得借助本机缓存补齐。

父 POM 也可由交付目录中的 POM 继续提供，坐标按实际继承链核实。清单不是有效 Maven 工程或者父引用成环时，不能判作已核实的零依赖工程。
