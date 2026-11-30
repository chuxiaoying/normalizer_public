record Amount(int units) {}
class Units {
    static int units() { return 99; }
}
class Worker {
    private final Amount Units;
    Worker(Amount units) { this.Units = units; }
    int read() { return this.Units.units(); }
}
class Calculator {
    static int summarize(int value) {
        return new Worker(new Amount(value)).read();
    }
}
