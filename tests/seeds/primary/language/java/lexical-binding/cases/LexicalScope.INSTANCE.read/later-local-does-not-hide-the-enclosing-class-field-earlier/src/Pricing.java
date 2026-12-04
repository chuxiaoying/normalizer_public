class Alternate { int adjust(int value) { return value + 100; } }
class Worker {
    int adjust(int value) { return value + 7; }
}
class Pricing {
    static final Worker primary = new Worker();
    static class Calculator {
        static int summarize(int value) {
            int adjusted = primary.adjust(value);
            Alternate primary = new Alternate();
            return adjusted;
        }
    }
}
