class Calculator {
    static int summarize(int value) {
        return new Offset(value).Offset(7);
    }
}

final class Offset {
    private final int base;
    Offset(int base) { this.base = base; }

    int Offset(int adjustment) { return base + adjustment; }
}
