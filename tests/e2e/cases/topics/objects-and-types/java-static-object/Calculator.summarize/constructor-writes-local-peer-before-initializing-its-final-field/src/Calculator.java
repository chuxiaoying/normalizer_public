class Counter { int units; }
class Amount {
    final int amount;
    Amount(Counter load, int units) {
        load.units = units + 3;
        this.amount = units;
    }
}
class Calculator {
    static int summarize(boolean priority) {
        Counter counter = new Counter();
        Amount amount = new Amount(counter, priority ? 5 : 2);
        return counter.units * 10 + amount.amount;
    }
}
