class Worker { int adjust(int count) { return count + 100; } }
class Calculator {
    static int adjust(int count) { return count + 7; }
    static int adjust(boolean rush) { return rush ? 13 : 17; }
    static int summarize(int value) {
        Worker Calculator = new Worker();
        return adjust(value);
    }
}
