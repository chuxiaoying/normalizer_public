interface Parent {
    int shift(int value);
}
interface Child extends Parent {
    private int shift(int value) { return value + 2; }
}
class Calculator {
    static int summarize(int value) { return value; }
}
