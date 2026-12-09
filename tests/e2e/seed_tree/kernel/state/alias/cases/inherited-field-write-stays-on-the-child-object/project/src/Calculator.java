class Base { int amount; }
class Child extends Base { }
class Calculator {
    static int summarize() {
        Child value = new Child();
        Base alias = value;
        alias.amount = 7;
        return value.amount;
    }
}
