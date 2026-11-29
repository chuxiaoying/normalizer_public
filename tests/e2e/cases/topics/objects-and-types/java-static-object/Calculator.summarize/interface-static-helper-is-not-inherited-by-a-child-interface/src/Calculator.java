interface Base {
    static int shift(int value) {
        return value + 2;
    }
}

interface Child extends Base {}

class Calculator {
    static int summarize(int value) {
        return Child.shift(value);
    }
}
