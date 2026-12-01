class Base { int amount; }
class Child extends Base { }
class Calculator {
    static int summarize() {
        Child value = new Child();
        value.amount = 7;
        return value.amount;
    }
}
