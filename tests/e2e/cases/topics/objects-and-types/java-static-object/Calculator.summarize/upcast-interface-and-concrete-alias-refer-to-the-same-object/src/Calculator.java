interface Parent { int fee(int units); }
final class Child implements Parent { public int fee(int units) { return units; } }
class Calculator {
    static boolean summarize() {
        Child child = new Child();
        Parent parent = child;
        return parent == child;
    }
}
